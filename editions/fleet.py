#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Devices, deployment profiles, compliance and licence seats of an organisation,
and the accounts that may manage them.
"""

import hashlib
import hmac
import json
import re
import secrets
import time
from typing import Dict, List, Optional, Tuple

import signing
from audit_log import AuditLog
from branding import validate_branding
from database import Database, identifier, text_field
from policy_engine import evaluate_compliance, load_edition_policy

ROLES = ("admin", "auditor", "teacher", "student")
COMMANDS = ("report", "lock_session")
OWNERSHIP = ("organization", "school", "personal")
SCHEMA = """
CREATE TABLE IF NOT EXISTS principals (
    name TEXT PRIMARY KEY, role TEXT NOT NULL, token_hash TEXT NOT NULL UNIQUE, expires_at REAL, student_id TEXT);
CREATE TABLE IF NOT EXISTS profiles (
    name TEXT PRIMARY KEY, edition TEXT NOT NULL, overrides TEXT NOT NULL, packages TEXT NOT NULL, branding TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS enrolment_tokens (
    token_hash TEXT PRIMARY KEY, profile TEXT NOT NULL REFERENCES profiles(name), ownership TEXT NOT NULL, class_id INTEGER,
    device_name TEXT NOT NULL, expires_at REAL NOT NULL, used_by TEXT);
CREATE TABLE IF NOT EXISTS devices (
    id TEXT PRIMARY KEY, name TEXT NOT NULL, profile TEXT NOT NULL REFERENCES profiles(name), ownership TEXT NOT NULL, class_id INTEGER,
    student_id TEXT, key TEXT NOT NULL, enrolled_at REAL NOT NULL, last_seen REAL, revoked INTEGER NOT NULL DEFAULT 0,
    serial INTEGER NOT NULL DEFAULT 0, policy_hash TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS nonces (device TEXT NOT NULL, nonce TEXT NOT NULL, at REAL NOT NULL, PRIMARY KEY (device, nonce));
CREATE TABLE IF NOT EXISTS reports (
    id INTEGER PRIMARY KEY, device TEXT NOT NULL REFERENCES devices(id), at REAL NOT NULL, serial INTEGER NOT NULL, posture TEXT NOT NULL, result TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS commands (
    id INTEGER PRIMARY KEY, device TEXT NOT NULL REFERENCES devices(id), command TEXT NOT NULL, created_at REAL NOT NULL, done_at REAL, ok INTEGER, output TEXT);
CREATE TABLE IF NOT EXISTS licences (
    id INTEGER PRIMARY KEY, product TEXT NOT NULL, vendor TEXT NOT NULL, seats INTEGER NOT NULL, expires_on TEXT, note TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS seats (
    licence INTEGER NOT NULL REFERENCES licences(id) ON DELETE CASCADE, holder TEXT NOT NULL, assigned_at REAL NOT NULL, PRIMARY KEY (licence, holder));
"""


def _hash(token: str) -> str:
    return hashlib.sha256(token.encode("utf-8")).hexdigest()  # tokens are random, so a plain hash is enough


def merge(base: Dict[str, object], changes: Dict[str, object]) -> Dict[str, object]:
    out = dict(base)
    for key, value in changes.items():
        out[key] = merge(out[key], value) if isinstance(value, dict) and isinstance(out.get(key), dict) else value
    return out


class Fleet:
    def __init__(self, database: Database, audit: AuditLog):
        self.database, self.audit = database, audit
        database.add_schema(SCHEMA)

    # --- Accounts -------------------------------------------------------------------
    def issue_token(self, actor: str, name: str, role: str, hours: Optional[float] = None, student_id: Optional[str] = None) -> str:
        """Creates the account or replaces its token. The token is shown once and only its hash is kept."""
        name = identifier(name)
        if role not in ROLES:
            raise ValueError(f"role must be one of {list(ROLES)}")
        if (role == "student") != bool(student_id):
            raise ValueError("a student account, and only that, needs a student_id")
        token = secrets.token_urlsafe(32)
        with self.database.connect() as db:
            db.execute("INSERT OR REPLACE INTO principals VALUES (?,?,?,?,?)", (name, role, _hash(token), time.time() + hours * 3600 if hours else None, student_id))
        self.audit.append(actor, "account.token", name, {"role": role})
        return token

    def principal(self, token: str) -> Optional[Dict[str, object]]:
        with self.database.connect() as db:
            row = db.execute("SELECT name, role, student_id, expires_at FROM principals WHERE token_hash=?", (_hash(token),)).fetchone()
        return dict(row) if row and (row["expires_at"] is None or row["expires_at"] > time.time()) else None

    def remove_principal(self, actor: str, name: str) -> None:
        with self.database.connect() as db:
            if not db.execute("DELETE FROM principals WHERE name=?", (name,)).rowcount:
                raise LookupError("account not found")
        self.audit.append(actor, "account.remove", name)

    # --- Deployment profiles -----------------------------------------------------------
    def save_profile(self, actor: str, name: str, edition: str, overrides: Optional[Dict[str, object]] = None,
                     packages: Optional[List[str]] = None, branding: Optional[Dict[str, object]] = None) -> Dict[str, object]:
        """What a group of devices gets: an edition policy with changes, Debian packages and branding."""
        name, base = identifier(name), load_edition_policy(edition)
        overrides = overrides or {}
        if not isinstance(overrides, dict) or set(overrides) - set(base) - {"activity"}:
            raise ValueError("overrides may only change sections of the edition policy")
        if "rbac" in overrides:
            raise ValueError("roles cannot be changed from a profile")
        for package in packages or []:
            if not re.fullmatch(r"[a-z0-9][a-z0-9+.\-]{1,99}", str(package)):
                raise ValueError(f"invalid package name: {package}")
        evaluate_compliance(merge(base, overrides), {})  # refuses values of the wrong type
        row = (name, edition, json.dumps(overrides), json.dumps(sorted(set(packages or []))), json.dumps(validate_branding(branding or {})))
        with self.database.connect() as db:
            db.execute("INSERT INTO profiles VALUES (?,?,?,?,?) ON CONFLICT (name) DO UPDATE SET edition=excluded.edition, overrides=excluded.overrides, "
                       "packages=excluded.packages, branding=excluded.branding", row)
        self.audit.append(actor, "profile.save", name, {"edition": edition, "overrides": overrides, "packages": packages or []})
        return self.profile(name)

    def profile(self, name: str) -> Dict[str, object]:
        with self.database.connect() as db:
            row = db.execute("SELECT * FROM profiles WHERE name=?", (name,)).fetchone()
        if row is None:
            raise LookupError("profile not found")
        out = {k: json.loads(row[k]) if k in ("overrides", "packages", "branding") else row[k] for k in row.keys()}
        policy = merge(load_edition_policy(str(out["edition"])), out["overrides"])
        policy.pop("rbac", None)
        return {**out, "policy": policy}

    def profiles(self) -> List[Dict[str, object]]:
        with self.database.connect() as db:
            return [dict(r) for r in db.execute("SELECT p.name, p.edition, COUNT(d.id) AS devices FROM profiles p LEFT JOIN devices d ON d.profile=p.name AND d.revoked=0 GROUP BY p.name ORDER BY p.name")]

    # --- Enrolment ------------------------------------------------------------------------
    def enrolment(self, actor: str, profile: str, names: List[str], ownership: str = "organization", class_id: Optional[int] = None, hours: float = 72) -> List[Dict[str, object]]:
        """One single-use enrolment file for each new device, to put on its installation medium."""
        self.profile(profile)
        if ownership not in OWNERSHIP:
            raise ValueError(f"ownership must be one of {list(OWNERSHIP)}")
        if not 1 <= len(names) <= 1000 or not 0 < hours <= 24 * 90:
            raise ValueError("give 1 to 1000 device names and at most 90 days")
        made, expires = [], time.time() + hours * 3600
        with self.database.connect() as db:
            for name in [identifier(n, "device name") for n in names]:
                token = secrets.token_urlsafe(24)
                db.execute("INSERT INTO enrolment_tokens VALUES (?,?,?,?,?,?,NULL)", (_hash(token), profile, ownership, class_id, name, expires))
                made.append({"device_name": name, "token": token, "expires_at": int(expires)})
        self.audit.append(actor, "enrolment.create", profile, {"devices": names, "ownership": ownership})
        return made

    def enrol(self, token: str) -> Dict[str, object]:
        device, key = "dev_" + secrets.token_hex(8), secrets.token_hex(32)
        with self.database.connect(exclusive=True) as db:
            row = db.execute("SELECT * FROM enrolment_tokens WHERE token_hash=? AND used_by IS NULL AND expires_at > ?", (_hash(token), time.time())).fetchone()
            if row is None:
                raise PermissionError("the enrolment token is wrong, used or expired")
            db.execute("INSERT INTO devices (id, name, profile, ownership, class_id, key, enrolled_at) VALUES (?,?,?,?,?,?,?)",
                       (device, row["device_name"], row["profile"], row["ownership"], row["class_id"], key, time.time()))
            db.execute("UPDATE enrolment_tokens SET used_by=? WHERE token_hash=?", (device, row["token_hash"]))
        self.audit.append(device, "device.enrol", str(row["device_name"]), {"profile": row["profile"]})
        return {"device": device, "key": key, "name": row["device_name"], "ownership": row["ownership"]}

    def authenticate(self, device: str, method: str, path: str, timestamp: str, nonce: str, signature: str, body: bytes) -> Dict[str, object]:
        """Checks a signed request. Each nonce is accepted once inside the time window."""
        if not re.fullmatch(r"\d{1,12}", timestamp) or not re.fullmatch(r"[0-9a-f]{32}", nonce):
            raise PermissionError("malformed signature headers")
        now = time.time()
        with self.database.connect(exclusive=True) as db:
            row = db.execute("SELECT * FROM devices WHERE id=? AND revoked=0", (device,)).fetchone()
            good = signing.request_signature(row["key"] if row else "00", method, path, timestamp, nonce, body)
            if not hmac.compare_digest(good, signature) or row is None:
                raise PermissionError("unknown device or wrong signature")
            if abs(now - int(timestamp)) > signing.MAX_SKEW:
                raise PermissionError("the request is too old; check the clock")
            db.execute("DELETE FROM nonces WHERE at < ?", (now - 2 * signing.MAX_SKEW - 60,))
            if not db.execute("INSERT OR IGNORE INTO nonces VALUES (?,?,?)", (device, nonce, now)).rowcount:
                raise PermissionError("the request was already used")
            db.execute("UPDATE devices SET last_seen=? WHERE id=?", (now, device))
        return dict(row)

    def devices(self) -> List[Dict[str, object]]:
        with self.database.connect() as db:
            rows = db.execute("SELECT d.id, d.name, d.profile, d.ownership, d.class_id, d.student_id, d.enrolled_at, d.last_seen, d.revoked, d.serial, "
                              "(SELECT result FROM reports r WHERE r.device=d.id ORDER BY r.id DESC LIMIT 1) AS result FROM devices d ORDER BY d.name").fetchall()
        return [{**dict(r), "revoked": bool(r["revoked"]), "result": json.loads(r["result"]) if r["result"] else None} for r in rows]

    def assign(self, actor: str, device: str, profile: Optional[str] = None, student_id: Optional[str] = None, class_id: Optional[int] = None) -> None:
        with self.database.connect() as db:
            row = db.execute("SELECT * FROM devices WHERE id=? AND revoked=0", (device,)).fetchone()
            if row is None:
                raise LookupError("device not found")
            if profile and not db.execute("SELECT 1 FROM profiles WHERE name=?", (profile,)).fetchone():
                raise LookupError("profile not found")
            db.execute("UPDATE devices SET profile=?, student_id=?, class_id=? WHERE id=?",
                       (profile or row["profile"], student_id if student_id is not None else row["student_id"], class_id if class_id is not None else row["class_id"], device))
        self.audit.append(actor, "device.assign", device, {"profile": profile, "student": student_id, "class": class_id})

    def revoke(self, actor: str, device: str) -> None:
        with self.database.connect() as db:
            if not db.execute("UPDATE devices SET revoked=1, key='' WHERE id=? AND revoked=0", (device,)).rowcount:
                raise LookupError("device not found")
        self.audit.append(actor, "device.revoke", device)

    # --- Policy, commands, reports --------------------------------------------------------------
    def signed_policy(self, device: Dict[str, object], exam: Optional[Dict[str, object]] = None) -> Dict[str, object]:
        """The serial rises whenever the content changes, so a device can refuse an older policy."""
        profile = self.profile(str(device["profile"]))
        policy = {"profile": profile["name"], "policy": profile["policy"], "packages": profile["packages"], "branding": profile["branding"],
                  "ownership": device["ownership"], "exam": exam}
        digest = hashlib.sha256(signing.canonical(policy)).hexdigest()
        with self.database.connect(exclusive=True) as db:
            db.execute("UPDATE devices SET serial=serial+1, policy_hash=? WHERE id=? AND policy_hash<>?", (digest, device["id"], digest))
            row = db.execute("SELECT serial, key FROM devices WHERE id=?", (device["id"],)).fetchone()
        return signing.sign_policy(row["key"], str(device["id"]), row["serial"], policy)

    def send_command(self, actor: str, device: str, command: str) -> int:
        if command not in COMMANDS:
            raise ValueError(f"command must be one of {list(COMMANDS)}")
        with self.database.connect() as db:
            if not db.execute("SELECT 1 FROM devices WHERE id=? AND revoked=0", (device,)).fetchone():
                raise LookupError("device not found")
            number = db.execute("INSERT INTO commands (device, command, created_at) VALUES (?,?,?)", (device, command, time.time())).lastrowid
        self.audit.append(actor, "device.command", device, {"command": command})
        return int(number)

    def pending(self, device: str) -> List[Dict[str, object]]:
        with self.database.connect() as db:
            return [dict(r) for r in db.execute("SELECT id, command FROM commands WHERE device=? AND done_at IS NULL AND created_at > ? ORDER BY id", (device, time.time() - 86400))]

    def finish_command(self, device: str, command_id: int, ok: bool, output: str) -> None:
        with self.database.connect() as db:
            if not db.execute("UPDATE commands SET done_at=?, ok=?, output=? WHERE id=? AND device=? AND done_at IS NULL", (time.time(), int(ok), output[:2000], command_id, device)).rowcount:
                raise LookupError("command not found")
        self.audit.append(device, "device.command_result", str(command_id), {"ok": ok})

    def commands(self, device: str) -> List[Dict[str, object]]:
        with self.database.connect() as db:
            return [dict(r) for r in db.execute("SELECT * FROM commands WHERE device=? ORDER BY id DESC LIMIT 100", (device,))]

    def report(self, device: Dict[str, object], posture: Dict[str, object], serial: int) -> Dict[str, object]:
        if not isinstance(posture, dict) or len(posture) > 50:
            raise ValueError("posture must be a small object")
        result = evaluate_compliance(self.profile(str(device["profile"]))["policy"], posture)
        with self.database.connect() as db:
            db.execute("INSERT INTO reports (device, at, serial, posture, result) VALUES (?,?,?,?,?)", (device["id"], time.time(), int(serial), json.dumps(posture), json.dumps(result)))
            db.execute("DELETE FROM reports WHERE device=? AND id NOT IN (SELECT id FROM reports WHERE device=? ORDER BY id DESC LIMIT 200)", (device["id"], device["id"]))
        return result

    def compliance(self, silent_days: float = 7) -> Dict[str, object]:
        rows, now = [d for d in self.devices() if not d["revoked"]], time.time()
        for d in rows:
            d["status"] = ("never_reported" if d["result"] is None else "silent" if now - float(d["last_seen"]) > silent_days * 86400
                           else "compliant" if d["result"]["compliant"] else "not_compliant" if d["result"]["failed_checks"] else "unknown")
        counts = {s: sum(d["status"] == s for d in rows) for s in ("compliant", "not_compliant", "unknown", "silent", "never_reported")}
        return {"generated_at": int(now), "devices": rows, "counts": counts}

    # --- Licences ---------------------------------------------------------------------------------
    def add_licence(self, actor: str, product: str, seats: int, vendor: str = "", expires_on: Optional[str] = None, note: str = "") -> Dict[str, object]:
        if not 1 <= int(seats) <= 1_000_000:
            raise ValueError("seats must be between 1 and 1000000")
        if expires_on:
            time.strptime(expires_on, "%Y-%m-%d")
        with self.database.connect() as db:
            number = db.execute("INSERT INTO licences (product, vendor, seats, expires_on, note) VALUES (?,?,?,?,?)",
                                (text_field(product, 200, "product"), text_field(vendor, 200, "vendor", False), int(seats), expires_on, text_field(note, 1000, "note", False))).lastrowid
        self.audit.append(actor, "licence.add", str(number), {"product": product, "seats": seats})
        return self.licence(int(number))

    def licence(self, number: int, today: Optional[str] = None) -> Dict[str, object]:
        with self.database.connect() as db:
            row = db.execute("SELECT * FROM licences WHERE id=?", (number,)).fetchone()
            if row is None:
                raise LookupError("licence not found")
            holders = [r["holder"] for r in db.execute("SELECT holder FROM seats WHERE licence=? ORDER BY assigned_at, holder", (number,))]
        expired = bool(row["expires_on"]) and row["expires_on"] < (today or time.strftime("%Y-%m-%d"))
        return {**dict(row), "holders": holders, "used": len(holders), "free": row["seats"] - len(holders), "expired": expired}

    def licences(self) -> List[Dict[str, object]]:
        with self.database.connect() as db:
            numbers = [r["id"] for r in db.execute("SELECT id FROM licences ORDER BY product, id")]
        return [self.licence(n) for n in numbers]

    def take_seat(self, actor: str, number: int, holder: str) -> Dict[str, object]:
        holder = identifier(holder, "holder")
        if self.licence(number)["expired"]:
            raise ValueError("the licence has expired")
        with self.database.connect(exclusive=True) as db:
            used = db.execute("SELECT COUNT(*) FROM seats WHERE licence=?", (number,)).fetchone()[0]
            seats = db.execute("SELECT seats FROM licences WHERE id=?", (number,)).fetchone()[0]
            held = db.execute("SELECT 1 FROM seats WHERE licence=? AND holder=?", (number, holder)).fetchone()
            if not held and used >= seats:
                raise ValueError("all seats are taken")
            db.execute("INSERT OR IGNORE INTO seats VALUES (?,?,?)", (number, holder, time.time()))
        self.audit.append(actor, "licence.assign", str(number), {"holder": holder})
        return self.licence(number)

    def free_seat(self, actor: str, number: int, holder: str) -> Dict[str, object]:
        with self.database.connect() as db:
            if not db.execute("DELETE FROM seats WHERE licence=? AND holder=?", (number, holder)).rowcount:
                raise LookupError("this holder has no seat")
        self.audit.append(actor, "licence.release", str(number), {"holder": holder})
        return self.licence(number)


def split_bearer(header: str) -> Tuple[str, str]:
    kind, _, token = (header or "").partition(" ")
    return kind.lower(), token.strip()
