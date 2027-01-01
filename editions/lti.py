#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
LTI 1.3 launch: lets Moodle, Canvas and other platforms open a Halal OS class
with their own sign-in. Covers the OpenID Connect login and the check of the
signed launch. Grades go back as CSV (see classroom.export_grades).
"""

import base64
import hashlib
import hmac
import json
import secrets
import time
from typing import Callable, Dict, Optional
from urllib.parse import urlencode, urlsplit

from database import Database

CLAIM = "https://purl.imsglobal.org/spec/lti/claim/"
SHA256_PREFIX = bytes.fromhex("3031300d060960864801650304020105000420")
SCHEMA = """
CREATE TABLE IF NOT EXISTS lti_platforms (issuer TEXT NOT NULL, client_id TEXT NOT NULL, deployment TEXT NOT NULL, auth_url TEXT NOT NULL, jwks TEXT NOT NULL,
    PRIMARY KEY (issuer, client_id));
CREATE TABLE IF NOT EXISTS lti_states (state TEXT PRIMARY KEY, nonce TEXT NOT NULL, issuer TEXT NOT NULL, client_id TEXT NOT NULL, expires_at REAL NOT NULL);
"""


class LaunchRefused(Exception):
    """The launch is not valid."""


def _b64(data: object) -> bytes:
    text = str(data)
    return base64.b64decode(text + "=" * (-len(text) % 4), altchars=b"-_", validate=True)


def verify_rs256(signed: bytes, signature: bytes, jwk: Dict[str, object]) -> bool:
    """RSASSA-PKCS1-v1_5 with SHA-256: build the only valid padded block and compare it whole."""
    n, e = int.from_bytes(_b64(jwk["n"]), "big"), int.from_bytes(_b64(jwk["e"]), "big")
    size = (n.bit_length() + 7) // 8
    if n.bit_length() < 2048 or e < 3 or e % 2 == 0 or len(signature) != size or int.from_bytes(signature, "big") >= n:
        return False
    digest = SHA256_PREFIX + hashlib.sha256(signed).digest()
    expected = b"\x00\x01" + b"\xff" * (size - len(digest) - 3) + b"\x00" + digest
    return hmac.compare_digest(pow(int.from_bytes(signature, "big"), e, n).to_bytes(size, "big"), expected)


class LtiTool:
    def __init__(self, database: Database, launch_url: str, clock: Callable[[], float] = time.time):
        self.database, self.launch_url, self.clock = database, launch_url, clock
        database.add_schema(SCHEMA)

    def register(self, issuer: str, client_id: str, deployment: str, auth_url: str, jwks: Dict[str, object]) -> None:
        """`jwks` is the content of the platform's public key set address; paste it again when the platform changes its keys."""
        if not all(str(u).startswith("https://") and urlsplit(str(u)).hostname for u in (issuer, auth_url)):
            raise ValueError("issuer and auth_url must be https addresses")
        keys = [k for k in (jwks.get("keys") or []) if isinstance(k, dict) and k.get("kty") == "RSA" and k.get("kid") and k.get("n") and k.get("e")] if isinstance(jwks, dict) else []
        if not keys or not client_id or not deployment:
            raise ValueError("client_id, deployment and at least one RSA key are required")
        with self.database.connect() as db:
            db.execute("INSERT OR REPLACE INTO lti_platforms VALUES (?,?,?,?,?)", (issuer, client_id, deployment, auth_url, json.dumps({"keys": keys})))

    def begin(self, params: Dict[str, str]) -> Dict[str, str]:
        """Step 1: the platform sends the user here. Returns the address to send them to and the state for a cookie."""
        issuer, client = params.get("iss", ""), params.get("client_id", "")
        with self.database.connect() as db:
            rows = db.execute("SELECT * FROM lti_platforms WHERE issuer=? AND (?='' OR client_id=?)", (issuer, client, client)).fetchall()
            if len(rows) != 1 or not params.get("login_hint"):
                raise LaunchRefused("unknown platform")
            row, state, nonce = rows[0], secrets.token_urlsafe(24), secrets.token_urlsafe(24)
            db.execute("DELETE FROM lti_states WHERE expires_at < ?", (self.clock(),))
            db.execute("INSERT INTO lti_states VALUES (?,?,?,?,?)", (state, nonce, row["issuer"], row["client_id"], self.clock() + 600))
        query = {"scope": "openid", "response_type": "id_token", "response_mode": "form_post", "prompt": "none", "client_id": row["client_id"],
                 "redirect_uri": self.launch_url, "login_hint": params["login_hint"], "state": state, "nonce": nonce}
        if params.get("lti_message_hint"):
            query["lti_message_hint"] = params["lti_message_hint"]
        return {"redirect": row["auth_url"] + ("&" if "?" in row["auth_url"] else "?") + urlencode(query), "state": state}

    def launch(self, id_token: str, state: str, cookie_state: str) -> Dict[str, object]:
        """Step 2: the signed launch. The state must match the cookie of the browser that began it, and works once."""
        if not state or not hmac.compare_digest(state.encode(), (cookie_state or "").encode()):
            raise LaunchRefused("this browser did not begin the launch")
        with self.database.connect(exclusive=True) as db:
            begun = db.execute("SELECT * FROM lti_states WHERE state=? AND expires_at > ?", (state, self.clock())).fetchone()
            if begun is None:
                raise LaunchRefused("the launch is too old or was already used")
            db.execute("DELETE FROM lti_states WHERE state=?", (state,))
            platform = db.execute("SELECT * FROM lti_platforms WHERE issuer=? AND client_id=?", (begun["issuer"], begun["client_id"])).fetchone()
        claims = self._verified(id_token, json.loads(platform["jwks"]) if platform else {"keys": []})
        audience = claims.get("aud") if isinstance(claims.get("aud"), list) else [claims.get("aud")]
        now = self.clock()
        try:
            in_time = float(claims["exp"]) > now - 60 and float(claims["iat"]) < now + 60
        except (KeyError, TypeError, ValueError):
            in_time = False
        problems = {
            "issuer": claims.get("iss") != begun["issuer"],
            "audience": begun["client_id"] not in audience or (len(audience) > 1 and claims.get("azp") != begun["client_id"]),
            "time": not in_time,
            "nonce": not hmac.compare_digest(str(claims.get("nonce", "")).encode(), begun["nonce"].encode()),
            "deployment": claims.get(CLAIM + "deployment_id") != platform["deployment"],
            "version": claims.get(CLAIM + "version") != "1.3.0",
            "message type": claims.get(CLAIM + "message_type") != "LtiResourceLinkRequest",
            "subject": not claims.get("sub"),
        }
        wrong = [name for name, bad in problems.items() if bad]
        if wrong:
            raise LaunchRefused(f"wrong {', '.join(wrong)}")
        roles = [str(r) for r in claims.get(CLAIM + "roles") or []]
        teacher = any(r.rsplit("#", 1)[-1] in ("Instructor", "TeachingAssistant", "ContentDeveloper") and "/membership" in r for r in roles)
        context = claims.get(CLAIM + "context") or {}
        return {"issuer": claims["iss"], "user": str(claims["sub"]), "name": claims.get("name"), "email": claims.get("email"), "role": "teacher" if teacher else "student",
                "context_id": context.get("id"), "context_title": context.get("title")}

    @staticmethod
    def _verified(token: str, jwks: Dict[str, object]) -> Dict[str, object]:
        if len(token) > 100_000 or token.count(".") != 2:
            raise LaunchRefused("malformed token")
        head, body, signature = token.split(".")
        try:
            header, claims, raw = json.loads(_b64(head)), json.loads(_b64(body)), _b64(signature)
        except ValueError as e:
            raise LaunchRefused("malformed token") from e
        if not isinstance(header, dict) or not isinstance(claims, dict) or header.get("alg") != "RS256":
            raise LaunchRefused("only RS256 tokens are accepted")
        key: Optional[Dict[str, object]] = next((k for k in jwks["keys"] if k["kid"] == header.get("kid")), None)
        if key is None or not verify_rs256(f"{head}.{body}".encode("ascii"), raw, key):
            raise LaunchRefused("wrong signature")
        return claims
