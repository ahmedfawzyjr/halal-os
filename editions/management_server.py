#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Management server for organisations, schools and their Halal OS devices.

    python3 management_server.py --db fleet.db --init-admin NAME      prints the first admin token
    python3 management_server.py --db fleet.db                        http://127.0.0.1:8095
    python3 management_server.py --db fleet.db --host 0.0.0.0 --cert server.pem --key server.key

People send "Authorization: Bearer TOKEN". Devices sign every request (see
signing.py). Any address other than loopback needs a TLS certificate.
"""

import argparse
import hashlib
import json
import os
import ssl
import sys
import time
from http.cookies import SimpleCookie
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Callable, Dict, List, Optional, Tuple
from urllib.parse import parse_qsl, urlsplit

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import curriculum  # noqa: E402
import signing  # noqa: E402
from audit_log import AuditLog  # noqa: E402
from branding import css_variables  # noqa: E402
from classroom import Classroom  # noqa: E402
from database import Database  # noqa: E402
from fleet import Fleet, split_bearer  # noqa: E402
from ldap_auth import LdapDirectory, LdapUnavailable  # noqa: E402
from lti import LaunchRefused, LtiTool  # noqa: E402
from policy_engine import check_rbac, load_edition_policy  # noqa: E402

LOOPBACK = ("127.0.0.1", "localhost", "::1")
MAX_BODY = 6_000_000
LOGIN_TRIES, LOGIN_WINDOW = 5, 900
SCHEMA = "CREATE TABLE IF NOT EXISTS lti_contexts (context_id TEXT PRIMARY KEY, class_id INTEGER NOT NULL);"


class Text:
    def __init__(self, text: str, mime: str):
        self.text, self.mime = text, mime


class Server:
    """Everything a request handler needs."""

    def __init__(self, database: Database, ldap: Optional[LdapDirectory] = None, group_roles: Optional[Dict[str, str]] = None, public_url: str = "http://127.0.0.1:8095"):
        self.database = database
        database.add_schema(SCHEMA)
        self.audit = AuditLog(database)
        self.fleet = Fleet(database, self.audit)
        self.classes = Classroom(database, self.audit)
        self.lti = LtiTool(database, public_url.rstrip("/") + "/lti/launch")
        self.ldap, self.group_roles = ldap, group_roles or {}
        self.secure_cookie = public_url.startswith("https://")
        self.policies = [load_edition_policy("enterprise"), load_edition_policy("education")]
        self._failures: Dict[str, List[float]] = {}

    def may(self, role: str, permission: str) -> bool:
        return any(check_rbac(p, role, permission) for p in self.policies) or (role == "admin" and permission.split(":")[0] in ("classroom", "exam"))

    def login(self, user: str, password: str) -> Dict[str, object]:
        """Directory sign-in. Gives a token for eight hours to members of a mapped group."""
        if self.ldap is None:
            raise LookupError("no directory is configured")
        now = time.time()
        recent = [t for t in self._failures.get(user.lower(), []) if now - t < LOGIN_WINDOW]
        if len(recent) >= LOGIN_TRIES:
            raise PermissionError("too many failed attempts; wait 15 minutes")
        role = self.ldap.role(user, password, self.group_roles)
        if role is None:
            if len(self._failures) > 10000:
                self._failures.clear()
            self._failures[user.lower()] = recent + [now]
            self.audit.append("directory", "login.refused", user[:100])
            raise PermissionError("wrong name or password, or no group with access")
        self._failures.pop(user.lower(), None)
        self.audit.append("directory", "login", user, {"role": role})
        return {"token": self.fleet.issue_token("directory", user, role, hours=8), "role": role, "expires_in": 8 * 3600}


Handler = Callable[[Server, Dict[str, object], Dict[str, object]], object]
ROUTES: Dict[Tuple[str, str], Tuple[Optional[str], Handler]] = {}


def route(method: str, path: str, permission: Optional[str]):
    def add(fn: Handler) -> Handler:
        ROUTES[(method, "/api/v1" + path)] = (permission, fn)
        return fn
    return add


def need(p: Dict[str, object], name: str) -> object:
    if p.get(name) in (None, ""):
        raise ValueError(f"'{name}' is required")
    return p[name]


def number(p: Dict[str, object], name: str, default: Optional[int] = None) -> int:
    value = p.get(name, default)
    if value is None or isinstance(value, bool):
        raise ValueError(f"'{name}' must be a whole number")
    return int(value)


def own_class(s: Server, who: Dict[str, object], p: Dict[str, object], teach: bool = True) -> int:
    class_id = number(p, "class_id")
    s.classes.check_access(who, class_id, teach)
    return class_id


def maybe(p: Dict[str, object], name: str) -> Optional[str]:
    return None if p.get(name) in (None, "") else str(p[name])


OK = {"ok": True}

# --- Fleet ---------------------------------------------------------------------------
route("GET", "/me", None)(lambda s, who, p: {k: who[k] for k in ("name", "role", "student_id")})
route("GET", "/devices", "fleet:manage")(lambda s, who, p: {"devices": s.fleet.devices()})
route("POST", "/devices/assign", "fleet:manage")(lambda s, who, p: s.fleet.assign(who["name"], str(need(p, "device")), maybe(p, "profile"), maybe(p, "student_id"), p.get("class_id") and number(p, "class_id")) or OK)
route("POST", "/devices/revoke", "fleet:manage")(lambda s, who, p: s.fleet.revoke(who["name"], str(need(p, "device"))) or OK)
route("POST", "/devices/command", "fleet:manage")(lambda s, who, p: {"id": s.fleet.send_command(who["name"], str(need(p, "device")), str(need(p, "command")))})
route("GET", "/devices/commands", "fleet:manage")(lambda s, who, p: {"commands": s.fleet.commands(str(need(p, "device")))})
route("GET", "/profiles", "fleet:manage")(lambda s, who, p: s.fleet.profile(str(p["name"])) if p.get("name") else {"profiles": s.fleet.profiles()})
route("POST", "/profiles", "policy:write")(lambda s, who, p: s.fleet.save_profile(who["name"], str(need(p, "name")), str(need(p, "edition")), p.get("overrides"), p.get("packages"), p.get("branding")))
route("GET", "/profiles/brand.css", "fleet:manage")(lambda s, who, p: Text(css_variables(s.fleet.profile(str(need(p, "name")))["branding"]), "text/css"))
route("POST", "/enrolment", "fleet:manage")(lambda s, who, p: {"devices": s.fleet.enrolment(
    who["name"], str(need(p, "profile")), list(need(p, "names")), str(p.get("ownership", "organization")), p.get("class_id") and number(p, "class_id"), float(p.get("hours", 72)))})
route("GET", "/compliance", "audit:read")(lambda s, who, p: _staff(who) or s.fleet.compliance(float(p.get("silent_days", 7))))
route("GET", "/audit", "audit:read")(lambda s, who, p: _staff(who) or {"entries": s.audit.entries(number(p, "limit", 100), number(p, "before") if "before" in p else None, str(p.get("action", "")), str(p.get("actor", ""))), "head": s.audit.head()})
route("GET", "/audit/verify", "audit:read")(lambda s, who, p: _staff(who) or s.audit.verify({"seq": number(p, "seq"), "hash": str(need(p, "hash"))} if "seq" in p else None))
route("GET", "/audit/export", "audit:read")(lambda s, who, p: _staff(who) or Text("\n".join(s.audit.export()) + "\n", "application/x-ndjson"))
route("GET", "/licences", "fleet:manage")(lambda s, who, p: {"licences": s.fleet.licences()})
route("POST", "/licences", "fleet:manage")(lambda s, who, p: s.fleet.add_licence(who["name"], str(need(p, "product")), number(p, "seats"), str(p.get("vendor", "")), maybe(p, "expires_on"), str(p.get("note", ""))))
route("POST", "/licences/assign", "fleet:manage")(lambda s, who, p: s.fleet.take_seat(who["name"], number(p, "id"), str(need(p, "holder"))))
route("POST", "/licences/release", "fleet:manage")(lambda s, who, p: s.fleet.free_seat(who["name"], number(p, "id"), str(need(p, "holder"))))
route("DELETE", "/accounts", "user:manage")(lambda s, who, p: s.fleet.remove_principal(who["name"], str(need(p, "name"))) or OK)


def _staff(who: Dict[str, object]) -> None:
    """The education policy lets teachers read audit entries of their classes only; the full log is for admins and auditors."""
    if who["role"] not in ("admin", "auditor"):
        raise PermissionError("only admins and auditors can see this")


@route("POST", "/accounts", "user:manage")
def _account(s: Server, who: Dict[str, object], p: Dict[str, object]) -> object:
    hours = float(p["hours"]) if p.get("hours") else None
    return {"name": p["name"], "token": s.fleet.issue_token(who["name"], str(need(p, "name")), str(need(p, "role")), hours, maybe(p, "student_id"))}


# --- School ---------------------------------------------------------------------------------
route("GET", "/classes", None)(lambda s, who, p: {"classes": s.classes.classes(who)})
route("POST", "/classes", "user:manage")(lambda s, who, p: {"id": s.classes.create_class(who["name"], str(need(p, "name")), str(need(p, "teacher")))})
route("GET", "/classes/roster", "classroom:manage")(lambda s, who, p: {"students": s.classes.roster(own_class(s, who, p))})
route("POST", "/classes/roster", "classroom:manage")(lambda s, who, p: s.classes.import_roster(who["name"], own_class(s, who, p), str(need(p, "csv"))))
route("DELETE", "/classes/roster", "classroom:manage")(lambda s, who, p: s.classes.remove_member(who["name"], own_class(s, who, p), str(need(p, "student_id"))) or OK)
route("GET", "/classes/assignments", None)(lambda s, who, p: {"assignments": s.classes.assignments(own_class(s, who, p, False), who["student_id"])})
route("POST", "/classes/assignments", "classroom:manage")(lambda s, who, p: {"id": s.classes.add_assignment(who["name"], own_class(s, who, p), str(need(p, "title")), str(p.get("body", "")), maybe(p, "due_on"), float(p.get("max_score", 100)))})
route("GET", "/classes/grades.csv", "classroom:manage")(lambda s, who, p: Text(s.classes.export_grades(own_class(s, who, p)), "text/csv"))
route("POST", "/classes/grades", "classroom:manage")(lambda s, who, p: s.classes.import_grades(who["name"], own_class(s, who, p), number(p, "assignment_id"), str(p["csv"])) if p.get("csv") else
                                                    s.classes.grade(who["name"], own_class(s, who, p), number(p, "assignment_id"), str(need(p, "student_id")), float(need(p, "score")), str(p.get("comment", ""))) or OK)
route("GET", "/classes/posts", None)(lambda s, who, p: {"posts": s.classes.posts(own_class(s, who, p, False), number(p, "after", 0))})
route("POST", "/classes/posts", None)(lambda s, who, p: {"id": s.classes.post(who["name"], own_class(s, who, p, False), str(need(p, "body")))})
route("DELETE", "/classes/posts", "classroom:manage")(lambda s, who, p: s.classes.remove_post(who["name"], own_class(s, who, p), number(p, "id")) or OK)
route("GET", "/courses", None)(lambda s, who, p: curriculum.build(str(p["course"]), number(p, "weeks", 0), number(p, "juz", 30)) if p.get("course") else {"courses": curriculum.courses()})
route("GET", "/classes/courses", None)(lambda s, who, p: {"courses": s.classes.courses(own_class(s, who, p, False), who["student_id"])})
route("POST", "/classes/courses", "classroom:manage")(lambda s, who, p: {"id": s.classes.add_course(who["name"], own_class(s, who, p), str(need(p, "course")), number(p, "weeks", 0), number(p, "juz", 30))})
route("GET", "/classes/exam", None)(lambda s, who, p: {"exam": s.classes.exam(own_class(s, who, p, False))})
route("POST", "/classes/exam", "exam:toggle")(lambda s, who, p: {"id": s.classes.start_exam(who["name"], own_class(s, who, p), str(need(p, "title")), need(p, "domains"), number(p, "minutes"))})
route("DELETE", "/classes/exam", "exam:toggle")(lambda s, who, p: s.classes.stop_exam(who["name"], own_class(s, who, p)) or OK)
route("GET", "/activity", None)(lambda s, who, p: s.classes.activity(who, str(p.get("student_id") or who["student_id"] or "")))


@route("POST", "/classes/lessons", None)
def _lesson(s: Server, who: Dict[str, object], p: Dict[str, object]) -> object:
    """Students mark their own lessons; a teacher names the student."""
    student = who["student_id"] if who["role"] == "student" else str(need(p, "student_id"))
    s.classes.finish_lesson(own_class(s, who, p, who["role"] != "student"), number(p, "course_id"), str(student), number(p, "week"), p.get("done", True) is True)
    return OK


@route("POST", "/lti/platforms", "user:manage")
def _platform(s: Server, who: Dict[str, object], p: Dict[str, object]) -> object:
    s.lti.register(str(need(p, "issuer")), str(need(p, "client_id")), str(need(p, "deployment")), str(need(p, "auth_url")), p.get("jwks") or {})
    s.audit.append(who["name"], "lti.register", str(p["issuer"]))
    return OK


@route("POST", "/lti/contexts", "user:manage")
def _context(s: Server, who: Dict[str, object], p: Dict[str, object]) -> object:
    """Connects a course of the platform with a class here."""
    class_id = own_class(s, who, p)
    with s.database.connect() as db:
        db.execute("INSERT OR REPLACE INTO lti_contexts VALUES (?,?)", (str(need(p, "context_id")), class_id))
    return OK


def lti_account(s: Server, launch: Dict[str, object]) -> Dict[str, object]:
    with s.database.connect() as db:
        row = db.execute("SELECT class_id FROM lti_contexts WHERE context_id=?", (launch["context_id"],)).fetchone()
    if row is None:
        raise LaunchRefused("this course is not connected with a class")
    if launch["role"] != "student":
        raise LaunchRefused("teachers sign in with their own account")
    student = "lti-" + hashlib.sha256(f"{launch['issuer']}\n{launch['user']}".encode("utf-8")).hexdigest()[:20]
    with s.database.connect() as db:
        db.execute("INSERT INTO students VALUES (?,?,?) ON CONFLICT (id) DO UPDATE SET name=excluded.name, email=excluded.email",
                   (student, str(launch["name"] or student)[:200], str(launch["email"] or "")[:200]))
        db.execute("INSERT OR IGNORE INTO members VALUES (?,?)", (row["class_id"], student))
    return {"token": s.fleet.issue_token("lti", student, "student", 8, student), "class_id": row["class_id"], "student_id": student}


# --- Devices -----------------------------------------------------------------------------------
def device_call(s: Server, device: Dict[str, object], method: str, path: str, p: Dict[str, object]) -> object:
    key = (method, path)
    if key == ("GET", "/device/policy"):
        exam = s.classes.exam(device["class_id"])
        return s.fleet.signed_policy(device, {k: exam[k] for k in ("title", "domains", "ends_at")} if exam else None)
    if key == ("POST", "/device/report"):
        return s.fleet.report(device, p.get("posture"), number(p, "serial"))
    if key == ("GET", "/device/commands"):
        return {"commands": s.fleet.pending(str(device["id"]))}
    if key == ("POST", "/device/commands"):
        s.fleet.finish_command(str(device["id"]), number(p, "id"), p.get("ok") is True, str(p.get("output", "")))
        return OK
    if key == ("POST", "/device/activity"):
        s.classes.record_activity(device, s.fleet.profile(str(device["profile"]))["policy"], str(need(p, "day")), p.get("minutes"))
        return OK
    raise LookupError("not found")


# --- HTTP ------------------------------------------------------------------------------------------
class RequestHandler(BaseHTTPRequestHandler):
    server_state: Server
    timeout = 30

    def _send(self, status: int, body: bytes, mime: str = "application/json; charset=utf-8", headers: Tuple[Tuple[str, str], ...] = ()) -> None:
        self.send_response(status)
        for name, value in (("Content-Type", mime), ("Content-Length", str(len(body))), ("Cache-Control", "no-store"), ("X-Content-Type-Options", "nosniff"), *headers):
            self.send_header(name, value)
        origin = self.headers.get("Origin")
        if origin and self._origin_allowed(origin):  # access needs a token, so this only lets the admin page read answers
            self.send_header("Access-Control-Allow-Origin", origin.replace("\r", "").replace("\n", ""))
            self.send_header("Vary", "Origin")
            self.send_header("Access-Control-Allow-Headers", "Authorization, Content-Type")
            self.send_header("Access-Control-Allow-Methods", "GET, POST, DELETE")
        self.end_headers()
        self.wfile.write(body)

    @staticmethod
    def _origin_allowed(origin: str) -> bool:
        listed = [o.strip() for o in os.environ.get("HALAL_ADMIN_ORIGINS", "").split(",") if o.strip()]
        try:
            return origin in listed or urlsplit(origin).hostname in LOOPBACK
        except ValueError:
            return False

    def _json(self, status: int, value: object) -> None:
        self._send(status, json.dumps(value, ensure_ascii=False).encode("utf-8"))

    def _handle(self) -> None:
        length = self.headers.get("Content-Length", "0")
        if self.headers.get("Transfer-Encoding") or not length.isdigit() or int(length) > MAX_BODY:
            self.close_connection = True
            self._json(413, {"error": "the body is too large"})
            return
        body = self.rfile.read(int(length))
        try:
            self._route(urlsplit(self.path), body)
        except PermissionError as e:
            self._json(403, {"error": str(e)})
        except LaunchRefused as e:
            self._json(403, {"error": f"launch refused: {e}"})
        except KeyError as e:
            self._json(400, {"error": f"invalid value: {e}"})
        except (LookupError, FileNotFoundError) as e:
            self._json(404, {"error": str(e)})
        except (ValueError, TypeError, AttributeError, OverflowError) as e:
            self._json(400, {"error": str(e)})
        except LdapUnavailable as e:
            self._json(503, {"error": str(e)})

    do_GET = do_POST = do_DELETE = _handle

    def do_OPTIONS(self) -> None:
        self._send(204, b"")

    def _route(self, url, body: bytes) -> None:
        s, method, path = self.server_state, self.command, url.path
        if path == "/health":
            self._json(200, {"status": "healthy", "service": "halal-management"})
            return
        if path.startswith("/device/"):
            self._device(method, path, body)
            return
        if path in ("/lti/login", "/lti/launch"):
            self._lti(path, url.query, body)
            return
        params: Dict[str, object] = dict(parse_qsl(url.query))
        if method == "POST":
            sent = json.loads(body.decode("utf-8") or "{}")
            if not isinstance(sent, dict):
                raise ValueError("the body must be a JSON object")
            params = sent
        if (method, path) == ("POST", "/api/v1/login"):
            self._json(200, s.login(str(params.get("user", "")), str(params.get("password", ""))))
            return
        kind, token = split_bearer(self.headers.get("Authorization", ""))
        who = s.fleet.principal(token) if kind == "bearer" and token else None
        if who is None:
            self._json(401, {"error": "sign in first"})
            return
        found = ROUTES.get((method, path))
        if found is None:
            raise LookupError("not found")
        permission, fn = found
        if permission and not s.may(str(who["role"]), permission):
            raise PermissionError(f"your role may not do this ({permission})")
        answer = fn(s, who, params)
        if isinstance(answer, Text):
            self._send(200, answer.text.encode("utf-8"), answer.mime + "; charset=utf-8")
        else:
            self._json(200, answer)

    def _device(self, method: str, path: str, body: bytes) -> None:
        s = self.server_state
        sent = json.loads(body.decode("utf-8")) if body else {}
        if (method, path) == ("POST", "/device/enrol"):
            self._json(200, s.fleet.enrol(str(sent.get("token", ""))))
            return
        h = self.headers
        nonce = h.get("X-Nonce", "")
        device = s.fleet.authenticate(h.get("X-Device", ""), method, path, h.get("X-Timestamp", ""), nonce, h.get("X-Signature", ""), body)
        try:
            status, answer = 200, device_call(s, device, method, path, sent)
        except PermissionError as e:
            status, answer = 403, {"error": str(e)}
        except (ValueError, TypeError) as e:
            status, answer = 400, {"error": str(e)}
        except LookupError as e:
            status, answer = 404, {"error": str(e)}
        out = json.dumps(answer, ensure_ascii=False).encode("utf-8")
        self._send(status, out, headers=(("X-Signature", signing.response_signature(str(device["key"]), nonce, status, out)),))

    def _lti(self, path: str, query: str, body: bytes) -> None:
        s = self.server_state
        params = dict(parse_qsl(query) + parse_qsl(body.decode("utf-8")))
        if path == "/lti/login":
            begun = s.lti.begin(params)
            flags = "; Secure; SameSite=None" if s.secure_cookie else "; SameSite=Lax"
            self._send(302, b"", headers=(("Location", begun["redirect"]), ("Set-Cookie", f"lti_state={begun['state']}; Path=/lti; HttpOnly; Max-Age=600{flags}")))
            return
        cookie = SimpleCookie(self.headers.get("Cookie", "")).get("lti_state")
        launch = s.lti.launch(params.get("id_token", ""), params.get("state", ""), cookie.value if cookie else "")
        self._json(200, lti_account(s, launch))

    def log_message(self, format: str, *args: object) -> None:
        pass


class HttpServer(ThreadingHTTPServer):
    daemon_threads = True

    def handle_error(self, request, client_address) -> None:
        if not isinstance(sys.exc_info()[1], (OSError, ssl.SSLError)):  # a client that went away is not news
            super().handle_error(request, client_address)


def create_server(state: Server, host: str = "127.0.0.1", port: int = 8095, cert: str = "", key: str = "") -> ThreadingHTTPServer:
    if host not in LOOPBACK and not cert:
        raise ValueError("listening on the network needs --cert and --key")
    server = HttpServer((host, port), type("BoundHandler", (RequestHandler,), {"server_state": state}))
    if cert:
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.minimum_version = ssl.TLSVersion.TLSv1_2
        context.load_cert_chain(cert, key or None)
        # The handshake runs in the request's thread, so a silent client cannot block the others.
        server.socket = context.wrap_socket(server.socket, server_side=True, do_handshake_on_connect=False)
    return server


def main() -> None:
    parser = argparse.ArgumentParser(description="Halal OS management server")
    parser.add_argument("--db", default="/var/lib/halal-os/management/fleet.db")
    parser.add_argument("--init-admin", metavar="NAME", help="create or reset an admin account, print its token and stop")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8095)
    parser.add_argument("--cert", default="")
    parser.add_argument("--key", default="")
    parser.add_argument("--public-url", default="http://127.0.0.1:8095")
    parser.add_argument("--ldap", metavar="FILE", help='JSON: {"url": "ldaps://...", "bind_template": "{user}@corp.example", "base_dn": "...", "group_roles": {"IT Admins": "admin"}}')
    args = parser.parse_args()
    ldap, roles = None, {}
    if args.ldap:
        with open(args.ldap, encoding="utf-8") as f:
            config = json.load(f)
        roles = config.pop("group_roles", {})
        if set(roles.values()) - {"admin", "auditor", "teacher"}:
            parser.error("group_roles may only name admin, auditor and teacher")
        ldap = LdapDirectory(**config)
    state = Server(Database(args.db), ldap, roles, args.public_url)
    if args.init_admin:
        print(state.fleet.issue_token("local console", args.init_admin, "admin"))
        return
    server = create_server(state, args.host, args.port, args.cert, args.key)
    print(f"Management server on {'https' if args.cert else 'http'}://{args.host}:{server.server_address[1]}")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        server.server_close()


if __name__ == "__main__":
    main()
