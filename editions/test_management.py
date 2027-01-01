#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Management server and device agent over real HTTP(S), directory sign-in, school tools, exam mode and LTI."""

import base64
import csv
import hashlib
import http.client
import io
import json
import os
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from datetime import date, datetime, timedelta
from http.server import BaseHTTPRequestHandler, HTTPServer
from unittest import mock
from urllib.parse import parse_qs, urlencode, urlsplit

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import branding
import curriculum
import device_agent
import exam_mode
import ldap_auth
import lti
import management_server
import signing
from audit_log import AuditLog
from database import Database
from device_agent import Agent, ServerError, collect_posture
from policy_engine import evaluate_compliance, load_edition_policy

PNG = "data:image/png;base64," + base64.b64encode(b"\x89PNG\r\n\x1a\n" + b"0" * 20).decode()


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.db = Database(os.path.join(self.tmp.name, "fleet.db"))

    def path(self, *parts):
        return os.path.join(self.tmp.name, *parts)

    def read(self, *parts):
        with open(self.path(*parts), encoding="utf-8") as f:
            return f.read()

    def program(self, name, script):
        os.makedirs(self.path("bin"), exist_ok=True)
        with open(self.path("bin", name), "w") as f:
            f.write("#!/bin/sh\n" + script + "\n")
        os.chmod(self.path("bin", name), 0o755)
        patch = mock.patch.dict(os.environ, {"PATH": self.path("bin") + os.pathsep + "/usr/bin:/bin"})
        patch.start()
        self.addCleanup(patch.stop)


class ServerCase(Base):
    def setUp(self):
        super().setUp()
        self.state = management_server.Server(self.db)
        self.admin = self.state.fleet.issue_token("test", "boss", "admin")
        self.server = self.serve(self.state)
        self.port = self.server.server_address[1]
        self.url = f"http://127.0.0.1:{self.port}"

    def serve(self, state, **kw):
        server = management_server.create_server(state, port=0, **kw)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        return server

    def raw(self, method, path, body=b"", headers=None):
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=10)
        try:
            conn.request(method, path, body, headers or {})
            resp = conn.getresponse()
            return resp.status, dict(resp.getheaders()), resp.read()
        finally:
            conn.close()

    def call(self, token, method, path, body=None):
        status, _, data = self.raw(method, "/api/v1" + path, json.dumps(body).encode() if body is not None else b"", {"Authorization": f"Bearer {token}"})
        return status, json.loads(data) if data[:1] in (b"{", b"[") else data.decode()

    def ok(self, token, method, path, body=None):
        status, data = self.call(token, method, path, body)
        self.assertEqual(status, 200, data)
        return data

    def agent(self, name="pc-1", profile="office", folder=None, **kw):
        token = self.ok(self.admin, "POST", "/enrolment", {"profile": profile, "names": [name], **kw})["devices"][0]["token"]
        agent = Agent(self.path(folder or name))
        agent.enrol(self.url, token)
        return agent, token

    def office(self, **kw):
        return self.ok(self.admin, "POST", "/profiles", {"name": "office", "edition": "enterprise", **kw})


class TestAudit(Base):
    def test_chain_finds_changes(self):
        log = AuditLog(self.db)
        for i in range(5):
            log.append("a", "x", str(i), {"n": i})
        head = log.head()
        self.assertEqual(log.verify(head), {"intact": True, "broken_at": None, "entries": 5})
        raw = sqlite3.connect(self.db.path)
        with self.assertRaises(sqlite3.DatabaseError):
            raw.execute("UPDATE audit SET actor='b' WHERE seq=3")
        raw.execute("DROP TRIGGER audit_no_update")
        raw.execute("DROP TRIGGER audit_no_delete")
        raw.execute("UPDATE audit SET actor='b' WHERE seq=3")
        raw.commit()
        self.assertEqual(log.verify()["broken_at"], 3)
        raw.execute("UPDATE audit SET actor='a' WHERE seq=3")
        raw.execute("DELETE FROM audit WHERE seq=5")
        raw.commit()
        raw.close()
        self.assertTrue(log.verify()["intact"])  # cutting the end needs the known head to be noticed
        self.assertFalse(log.verify(head)["intact"])
        self.assertEqual(len([json.loads(x) for x in log.export()]), 4)

    def test_parallel_writers_keep_one_chain(self):
        log = AuditLog(self.db)
        threads = [threading.Thread(target=lambda: [log.append("t", "x") for _ in range(10)]) for _ in range(5)]
        [t.start() for t in threads]
        [t.join() for t in threads]
        self.assertEqual(log.verify()["entries"], 50)


class TestAccess(ServerCase):
    def test_roles(self):
        self.assertEqual(self.call("", "GET", "/devices")[0], 401)
        self.assertEqual(self.call("x" * 43, "GET", "/devices")[0], 401)
        auditor = self.ok(self.admin, "POST", "/accounts", {"name": "eye", "role": "auditor"})["token"]
        teacher = self.ok(self.admin, "POST", "/accounts", {"name": "teach", "role": "teacher"})["token"]
        self.assertTrue(self.ok(auditor, "GET", "/audit/verify")["intact"])
        self.assertEqual(self.call(auditor, "POST", "/profiles", {"name": "x", "edition": "enterprise"})[0], 403)
        for path in ("/audit", "/audit/export", "/compliance", "/devices"):
            self.assertEqual(self.call(teacher, "GET", path)[0], 403, path)
        self.ok(self.admin, "DELETE", "/accounts?name=eye")
        self.assertEqual(self.call(auditor, "GET", "/audit")[0], 401)
        expired = self.state.fleet.issue_token("t", "old", "admin", hours=-1)
        self.assertEqual(self.call(expired, "GET", "/devices")[0], 401)
        with open(self.db.path, "rb") as f:
            self.assertNotIn(self.admin.encode(), f.read())
        self.assertEqual(os.stat(self.db.path).st_mode & 0o777, 0o600)

    def test_network_needs_tls_and_origin_is_limited(self):
        with self.assertRaises(ValueError):
            management_server.create_server(self.state, "0.0.0.0", 0)
        self.assertNotIn("Access-Control-Allow-Origin", self.raw("GET", "/health", headers={"Origin": "https://evil.example"})[1])
        self.assertIn("Access-Control-Allow-Origin", self.raw("GET", "/health", headers={"Origin": "http://localhost:3000"})[1])
        self.assertEqual(self.raw("POST", "/api/v1/login", headers={"Content-Length": str(10 ** 9)})[0], 413)

    @unittest.skipUnless(shutil.which("openssl"), "needs openssl")
    def test_agent_over_tls_checks_the_certificate(self):
        cert, key = self.path("c.pem"), self.path("k.pem")
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", cert, "-days", "2", "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost"],
                       check=True, capture_output=True)
        port = self.serve(self.state, cert=cert, key=key).server_address[1]
        self.office()
        token = self.ok(self.admin, "POST", "/enrolment", {"profile": "office", "names": ["tls"]})["devices"][0]["token"]
        with self.assertRaises(ServerError):
            Agent(self.path("a")).enrol(f"https://localhost:{port}", token)
        good = Agent(self.path("b"), cert)
        good.enrol(f"https://localhost:{port}", token)
        self.assertEqual(good.update_policy()["profile"], "office")
        with self.assertRaises(ServerError):
            Agent(self.path("c")).enrol("http://manage.example", token)


class TestFleet(ServerCase):
    def test_enrol_policy_report(self):
        self.office(overrides={"security_baseline": {"require_secure_boot": False}}, branding={"organization_name": "Test Org", "primary_color": "#0F766E", "logo": PNG})
        agent, token = self.agent()
        with self.assertRaises(ServerError):
            Agent(self.path("second")).enrol(self.url, token)  # a token works once
        policy = agent.update_policy()
        self.assertFalse(policy["policy"]["security_baseline"]["require_secure_boot"])
        self.assertTrue(policy["policy"]["security_baseline"]["require_mfa"])
        self.assertEqual(policy["branding"]["organization_name"], "Test Org")
        self.assertEqual(os.stat(self.path("pc-1", "device.json")).st_mode & 0o777, 0o600)
        self.assertEqual(json.loads(self.read("pc-1", "effective.json"))["serial"], 1)
        agent.update_policy()
        self.assertEqual(self.ok(self.admin, "GET", "/devices")["devices"][0]["serial"], 1)  # unchanged content, same serial
        self.assertIn("--brand-primary: #0f766e", self.ok(self.admin, "GET", "/profiles/brand.css?name=office"))
        self.assertEqual(self.ok(self.admin, "GET", "/compliance")["counts"]["never_reported"], 1)
        with mock.patch.object(device_agent, "collect_posture", return_value={"luks_enabled": False, "pbkdf2_iterations": None}):
            result = agent.report()
        self.assertEqual((result["compliant"], result["unknown_checks"]), (False, ["pbkdf2_strength"]))
        self.assertIn("disk_encryption_luks", result["failed_checks"])
        self.assertEqual(self.ok(self.admin, "GET", "/compliance")["counts"]["not_compliant"], 1)

    def test_commands(self):
        self.office()
        agent, _ = self.agent()
        device = self.ok(self.admin, "GET", "/devices")["devices"][0]["id"]
        self.program("loginctl", f'echo "$@" > "{self.path("locked")}"')
        for command in ("lock_session", "report"):
            self.ok(self.admin, "POST", "/devices/command", {"device": device, "command": command})
        self.assertEqual(self.call(self.admin, "POST", "/devices/command", {"device": device, "command": "rm -rf /"})[0], 400)
        self.assertEqual(agent.run_commands(), [{"command": "lock_session", "ok": True}, {"command": "report", "ok": True}])
        self.assertEqual(self.read("locked").strip(), "lock-sessions")
        self.assertEqual(agent.run_commands(), [])
        self.assertTrue(all(c["ok"] for c in self.ok(self.admin, "GET", f"/devices/commands?device={device}")["commands"]))
        self.ok(self.admin, "POST", "/devices/revoke", {"device": device})
        with self.assertRaises(ServerError):
            agent.update_policy()
        self.assertTrue(self.ok(self.admin, "GET", "/audit/verify")["intact"])
        self.assertIn("device.revoke", [e["action"] for e in self.ok(self.admin, "GET", "/audit")["entries"]])

    def test_forged_and_replayed_requests(self):
        self.office()
        agent, _ = self.agent()
        me = agent._load("device.json")

        def send(method="GET", path="/device/policy", body=b"", age=0, nonce="a" * 32, key=None, signed_path=None):
            stamp = str(int(time.time()) - age)
            sig = signing.request_signature(key or me["key"], method, signed_path or path, stamp, nonce, body)
            return self.raw(method, path, body, {"X-Device": me["device"], "X-Timestamp": stamp, "X-Nonce": nonce, "X-Signature": sig})[0]
        self.assertEqual(send(), 200)
        self.assertEqual(send(), 403)  # same nonce
        self.assertEqual(send(nonce="b" * 32, age=900), 403)
        self.assertEqual(send(nonce="c" * 32, key="00" * 32), 403)
        self.assertEqual(send(nonce="d" * 32, path="/device/commands", signed_path="/device/policy"), 403)

    def test_changed_or_old_policy_is_refused(self):
        self.office()
        agent, _ = self.agent()
        agent.update_policy()
        first = agent._load("policy.json")
        self.office(packages=["ldap-utils"])
        agent.update_policy()
        me = agent._load("device.json")
        with self.assertRaises(signing.BadSignature):
            signing.open_policy(me["key"], me["device"], first, last_serial=2)
        with self.assertRaises(signing.BadSignature):
            signing.open_policy(me["key"], "dev_other", agent._load("policy.json"))
        changed = agent._load("policy.json")
        changed["policy"]["packages"] = ["evil"]
        agent._save("policy.json", changed, 0o600)
        with self.assertRaises(signing.BadSignature):
            agent.policy()

    def test_answer_from_another_server_is_refused(self):
        self.office()
        agent, _ = self.agent()

        class Impostor(BaseHTTPRequestHandler):
            def do_GET(self):
                self.send_response(200)
                self.end_headers()
                self.wfile.write(b'{"commands": []}')

            def log_message(self, *a):
                pass
        fake = HTTPServer(("127.0.0.1", 0), Impostor)
        threading.Thread(target=fake.serve_forever, daemon=True).start()
        self.addCleanup(fake.server_close)
        self.addCleanup(fake.shutdown)
        agent._save("device.json", {**agent._load("device.json"), "server": f"http://127.0.0.1:{fake.server_address[1]}"}, 0o600)
        with self.assertRaises(signing.BadSignature):
            agent.run_commands()

    def test_packages_of_a_profile_are_installed(self):
        self.office(packages=["have", "want"])
        agent, _ = self.agent()
        agent.update_policy()
        self.program("dpkg-query", 'case "$3" in have) printf "install ok installed";; *) exit 1;; esac')
        self.program("apt-get", f'echo "$@" > "{self.path("apt")}"')
        self.assertEqual(agent.install_packages(), {"wanted": ["have", "want"], "installed": ["want"], "error": None})
        self.assertEqual(self.read("apt").strip(), "install -y --no-install-recommends -- want")
        for bad in ({"packages": ["--help"]}, {"packages": ["a b"]}, {"edition": "../cloud"}, {"overrides": {"rbac": {}}}, {"overrides": {"x": 1}},
                    {"overrides": {"security_baseline": {"min_pbkdf2_iterations": "many"}}}):
            self.assertIn(self.call(self.admin, "POST", "/profiles", {"name": "bad", "edition": "enterprise", **bad})[0], (400, 404), bad)

    def test_bulk_enrolment_and_reassignment(self):
        self.office()
        self.ok(self.admin, "POST", "/profiles", {"name": "lab", "edition": "education"})
        made = self.ok(self.admin, "POST", "/enrolment", {"profile": "office", "names": [f"pc-{i}" for i in range(50)]})["devices"]
        self.assertEqual(len({d["token"] for d in made}), 50)
        agent, _ = self.agent("one")
        device = self.ok(self.admin, "GET", "/devices")["devices"][0]["id"]
        self.ok(self.admin, "POST", "/devices/assign", {"device": device, "profile": "lab"})
        self.assertEqual(agent.update_policy()["policy"]["edition"], "education")

    def test_licences(self):
        lic = self.ok(self.admin, "POST", "/licences", {"product": "CAD", "seats": 2, "expires_on": "2099-01-01"})
        for holder in ("a", "b", "a"):
            self.ok(self.admin, "POST", "/licences/assign", {"id": lic["id"], "holder": holder})
        status, answer = self.call(self.admin, "POST", "/licences/assign", {"id": lic["id"], "holder": "c"})
        self.assertEqual((status, answer["error"]), (400, "all seats are taken"))
        self.ok(self.admin, "POST", "/licences/release", {"id": lic["id"], "holder": "a"})
        self.ok(self.admin, "POST", "/licences/assign", {"id": lic["id"], "holder": "c"})
        self.assertEqual(self.ok(self.admin, "GET", "/licences")["licences"][0]["holders"], ["b", "c"])
        old = self.ok(self.admin, "POST", "/licences", {"product": "Old", "seats": 1, "expires_on": "2020-01-01"})
        self.assertTrue(old["expired"])
        self.assertEqual(self.call(self.admin, "POST", "/licences/assign", {"id": old["id"], "holder": "a"})[0], 400)


class TestPosture(Base):
    def write(self, path, data):
        full = self.path(path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "wb") as f:
            f.write(data)

    def test_real_files_are_read(self):
        self.assertEqual(set(collect_posture(self.path("empty")).values()), {None})
        self.write("r/sys/block/dm-0/dm/uuid", b"CRYPT-LUKS2-abc")
        self.write("r/sys/firmware/efi/efivars/SecureBoot-8be4", b"\x06\0\0\0\x01")
        self.write("r/etc/pam.d/common-auth", b"auth required pam_u2f.so\n")
        self.write("r/etc/systemd/journald.conf", b"#MaxRetentionSec=0\nMaxRetentionSec=1year\n")
        self.write("r/etc/apt/sources.list", b"# deb [trusted=yes] x\ndeb http://deb.debian.org/debian stable main\n")
        os.makedirs(self.path("r/etc/systemd/system/multi-user.target.wants"))
        p = collect_posture(self.path("r"))
        self.assertEqual(p, {"luks_enabled": True, "secure_boot": True, "mfa_enabled": True, "pbkdf2_iterations": None, "telemetry_enabled": False,
                             "audit_retention_days": 365, "unsigned_packages_allowed": False})
        result = evaluate_compliance(load_edition_policy("enterprise"), p)
        self.assertEqual((result["failed_checks"], result["unknown_checks"], result["compliant"]), ([], ["pbkdf2_strength"], False))
        self.write("r/etc/apt/sources.list", b"deb [arch=amd64 trusted=yes] http://x y z\n")
        self.assertTrue(collect_posture(self.path("r"))["unsigned_packages_allowed"])


class TestBranding(unittest.TestCase):
    def test_validation(self):
        good = branding.validate_branding({"primary_color": "#0F766E", "background_color": "#ffffff", "logo": PNG, "support_url": "https://help.example"})
        self.assertEqual(good["primary_color"], "#0f766e")
        svg = "data:image/svg+xml;base64," + base64.b64encode(b"<svg onload=x>").decode()
        for bad in ({"logo": svg}, {"logo": PNG.replace("png", "jpeg")}, {"logo": "https://x.example/a.png"}, {"primary_color": "red;}"}, {"css": "x"}, {"support_url": "javascript:x"},
                    {"primary_color": "#ffffff", "background_color": "#fefefe"}, {"organization_name": "x" * 101}):
            with self.assertRaises(ValueError):
                branding.validate_branding(bad)


class TestDirectory(Base):
    WHOAMI = ('while [ $# -gt 0 ]; do case "$1" in -y) pw=$(cat "$2"); stat -L -c %F "$2" > "{d}/mode";; -D) who=$2;; esac; shift; done\n'
              '[ "$who" = "down@corp.example" ] && {{ echo "Can\'t contact LDAP server (-1)" >&2; exit 255; }}\n'
              '[ "$pw" = "s3cret \'\\$x" ] || exit 49\n')

    def setUp(self):
        super().setUp()
        begin = f'echo "$@" >> "{self.path("args")}"\n' + self.WHOAMI.format(d=self.tmp.name)
        self.program("ldapwhoami", begin + 'echo "u:CORP\\\\$who"')
        group = base64.b64encode("CN=معلمون,DC=corp".encode()).decode()
        self.program("ldapsearch", begin + f'printf "dn: x\\nmemberOf: CN=IT\\\\, Admins,OU=g,DC=corp\\nmemberOf:: {group}\\n"')
        self.ldap = ldap_auth.LdapDirectory("ldaps://dc.corp.example", "{user}@corp.example", "DC=corp,DC=example")

    def test_login(self):
        good = "s3cret '$x"
        self.assertTrue(self.ldap.check_login("sara", good))
        self.assertFalse(self.ldap.check_login("sara", "wrong"))
        with open(self.path("args")) as f:
            args = f.read()
        self.assertIn("-o nettimeout=8", args)  # the real program refuses unknown -o names
        self.assertNotIn("s3cret", args)
        self.assertIn("-H ldaps://dc.corp.example -D sara@corp.example", args)
        self.assertEqual(self.read("mode").strip(), "fifo")  # never a file on the disk
        before = len(args)
        for user, password in (("sara", ""), ("", good), ("a,dc=x", good), ("-x", good), ("sara", "a\0b")):
            self.assertFalse(self.ldap.check_login(user, password))
        self.assertEqual(os.path.getsize(self.path("args")), before)  # never asked the directory
        with self.assertRaises(ldap_auth.LdapUnavailable):
            self.ldap.check_login("down", good)
        self.assertEqual(self.ldap.groups("sara", good), ["IT, Admins", "معلمون"])
        self.assertEqual(self.ldap.role("sara", good, {"معلمون": "teacher"}), "teacher")
        self.assertIsNone(self.ldap.role("sara", good, {"Other": "admin"}))

    def test_anonymous_answer_and_missing_program(self):
        self.program("ldapwhoami", "echo anonymous")
        self.assertFalse(self.ldap.check_login("sara", "x"))
        with mock.patch("ldap_auth.shutil.which", return_value=None), self.assertRaises(ldap_auth.LdapUnavailable):
            self.ldap.check_login("sara", "x")
        plain = ldap_auth.LdapDirectory("ldap://dc.corp.example", "{user}@corp.example")
        self.assertTrue(plain.starttls)
        for url in ("http://x", "ldaps://x -ZZ", "ldapi:///"):
            with self.assertRaises(ValueError):
                ldap_auth.LdapDirectory(url, "{user}")

    def test_server_login(self):
        state = management_server.Server(self.db, self.ldap, {"IT, Admins": "admin"})
        token = state.login("sara", "s3cret '$x")["token"]
        self.assertEqual(state.fleet.principal(token)["role"], "admin")
        for _ in range(5):
            with self.assertRaises(PermissionError):
                state.login("Sara", "wrong")
        with self.assertRaisesRegex(PermissionError, "15 minutes"):
            state.login("sara", "s3cret '$x")
        self.assertEqual(len(state.audit.entries(action="login.refused")), 5)


class SchoolCase(ServerCase):
    def setUp(self):
        super().setUp()
        self.teacher = self.state.fleet.issue_token("t", "ustaz", "teacher")
        self.other = self.state.fleet.issue_token("t", "other", "teacher")
        self.cls = self.ok(self.admin, "POST", "/classes", {"name": "5A", "teacher": "ustaz"})["id"]
        r = self.ok(self.teacher, "POST", "/classes/roster", {"class_id": self.cls, "csv": "\ufeffstudent_id,name,email\ns1,Student One,\ns2,=SUM(A1),\nbad id,X,\n"})
        self.assertEqual((r["added"], r["rejected"][0]["line"]), (2, 4))
        self.student = self.state.fleet.issue_token("t", "s1", "student", student_id="s1")
        self.stranger = self.state.fleet.issue_token("t", "s9", "student", student_id="s9")


class TestClassroom(SchoolCase):
    def test_only_the_class_has_access(self):
        q = f"class_id={self.cls}"
        for path in (f"/classes/roster?{q}", f"/classes/posts?{q}", f"/classes/grades.csv?{q}", f"/classes/assignments?{q}"):
            self.assertEqual(self.call(self.other, "GET", path)[0], 403, path)
            self.assertEqual(self.call(self.stranger, "GET", path)[0], 403, path)
        self.assertEqual(self.call(self.student, "GET", f"/classes/roster?{q}")[0], 403)
        self.assertEqual(self.call(self.student, "POST", "/classes/grades", {"class_id": self.cls, "assignment_id": 1, "student_id": "s1", "score": 100})[0], 403)
        self.assertEqual(len(self.ok(self.student, "GET", "/classes")["classes"]), 1)
        self.assertEqual(self.ok(self.stranger, "GET", "/classes")["classes"], [])

    def test_grades_in_and_out(self):
        a = self.ok(self.teacher, "POST", "/classes/assignments", {"class_id": self.cls, "title": "Homework", "due_on": "2027-02-01", "max_score": 20})["id"]
        r = self.ok(self.teacher, "POST", "/classes/grades", {"class_id": self.cls, "assignment_id": a, "csv": "student_id,score,comment\ns1,18,good\ns2,25,\nnobody,1,\ns2,nan,\n"})
        self.assertEqual((r["imported"], len(r["rejected"])), (1, 3))
        self.assertEqual(self.ok(self.student, "GET", f"/classes/assignments?class_id={self.cls}")["assignments"][0]["grade"], {"score": 18.0, "comment": "good"})
        rows = list(csv.reader(io.StringIO(self.ok(self.teacher, "GET", f"/classes/grades.csv?class_id={self.cls}"))))
        self.assertEqual(rows, [["student_id", "name", "Homework"], ["s2", "'=SUM(A1)", ""], ["s1", "Student One", "18"]])
        self.assertEqual(self.call(self.teacher, "POST", "/classes/roster", {"class_id": self.cls, "csv": "a,b\n1,2\n"})[0], 400)

    def test_discussion(self):
        post = self.ok(self.student, "POST", "/classes/posts", {"class_id": self.cls, "body": "السلام عليكم"})["id"]
        self.assertEqual(self.call(self.student, "DELETE", f"/classes/posts?class_id={self.cls}&id={post}")[0], 403)
        self.assertEqual(self.ok(self.teacher, "GET", f"/classes/posts?class_id={self.cls}")["posts"][0]["author"], "s1")
        self.ok(self.teacher, "DELETE", f"/classes/posts?class_id={self.cls}&id={post}")
        self.assertIsNone(self.ok(self.student, "GET", f"/classes/posts?class_id={self.cls}")["posts"][0]["body"])

    def test_course_progress(self):
        self.assertEqual(len(self.ok(self.student, "GET", "/courses")["courses"]), 4)
        c = self.ok(self.teacher, "POST", "/classes/courses", {"class_id": self.cls, "course": "memorize-juz", "weeks": 20})["id"]
        self.ok(self.student, "POST", "/classes/lessons", {"class_id": self.cls, "course_id": c, "week": 1, "student_id": "s2"})
        self.assertEqual(self.call(self.student, "POST", "/classes/lessons", {"class_id": self.cls, "course_id": c, "week": 21})[0], 404)
        self.assertEqual(self.ok(self.student, "GET", f"/classes/courses?class_id={self.cls}")["courses"][0]["done"], [1])
        self.assertEqual(self.ok(self.teacher, "GET", f"/classes/courses?class_id={self.cls}")["courses"][0]["done"], {"s1": [1]})


class TestStudentActivity(SchoolCase):
    def setUp(self):
        super().setUp()
        self.ok(self.admin, "POST", "/profiles", {"name": "lab", "edition": "education", "overrides": {"activity": {"enabled": True, "hours": [8, 15], "apps": {"libreoffice-writer": "Writer", "gcompris-qt": "GCompris"}}}})
        os.makedirs(self.path("proc", "12"))
        with open(self.path("proc", "12", "comm"), "w") as f:
            f.write("libreoffice-wri\n")
        today = datetime.now()
        self.at = datetime(today.year, today.month, today.day, 9, 0)

    def device(self, ownership, name="lab1"):
        agent, _ = self.agent(name, "lab", ownership=ownership, class_id=self.cls)
        device = agent._load("device.json")["device"]
        self.ok(self.admin, "POST", "/devices/assign", {"device": device, "student_id": "s1"})
        agent.update_policy()
        return agent

    def test_school_device(self):
        agent = self.device("school")
        for _ in range(3):
            agent.sample_activity(self.at, self.path("proc"))
        self.assertEqual(agent.sample_activity(self.at.replace(hour=16), self.path("proc")), {})
        self.assertTrue(agent.send_activity())
        own = self.ok(self.student, "GET", "/activity")
        self.assertEqual([(d["app"], d["minutes"]) for d in own["days"]], [("Writer", 3)])
        self.assertEqual(own["viewed_by"], [])
        self.assertEqual(self.ok(self.teacher, "GET", "/activity?student_id=s1")["days"], own["days"])
        self.assertEqual([v["viewer"] for v in self.ok(self.student, "GET", "/activity")["viewed_by"]], ["ustaz"])
        for token in (self.other, self.stranger, self.admin):
            self.assertEqual(self.call(token, "GET", "/activity?student_id=s1")[0], 403)
        with open(self.path("lab1", "activity.json"), encoding="utf-8") as f:
            self.assertEqual(json.load(f)["minutes"], {"Writer": 3})
        self.assertEqual(os.stat(self.path("lab1", "activity.json")).st_mode & 0o777, 0o644)
        with self.assertRaises(ServerError):
            agent.call("POST", "/device/activity", {"day": date.today().isoformat(), "minutes": {"Private chat": 5}})

    def test_personal_device_is_never_watched(self):
        agent = self.device("personal")
        self.assertEqual(agent.sample_activity(self.at, self.path("proc")), {})
        self.assertFalse(agent.send_activity())
        with self.assertRaises(ServerError):  # and the server would refuse it
            agent.call("POST", "/device/activity", {"day": date.today().isoformat(), "minutes": {"Writer": 5}})


class TestExam(SchoolCase):
    def test_exam_reaches_the_device_and_ends(self):
        self.ok(self.admin, "POST", "/profiles", {"name": "lab", "edition": "education"})
        agent, _ = self.agent("lab1", "lab", ownership="school", class_id=self.cls)
        agent.update_policy()
        self.assertIsNone(agent.exam)
        self.assertEqual(self.call(self.student, "POST", "/classes/exam", {"class_id": self.cls, "title": "x", "domains": ["a.example"], "minutes": 5})[0], 403)
        self.ok(self.teacher, "POST", "/classes/exam", {"class_id": self.cls, "title": "Fiqh", "domains": ["exam.example"], "minutes": 30})
        self.assertEqual(self.call(self.teacher, "POST", "/classes/exam", {"class_id": self.cls, "title": "x", "domains": ["a.example"], "minutes": 5})[0], 400)
        agent.update_policy()
        first = agent.exam
        self.assertTrue(first.status()["active"])
        agent.update_policy()
        self.assertIs(agent.exam, first)
        self.ok(self.teacher, "DELETE", f"/classes/exam?class_id={self.cls}")
        agent.update_policy()
        self.assertIsNone(agent.exam)

    def test_proxy_only_reaches_the_exam(self):
        class Site(BaseHTTPRequestHandler):
            def do_GET(self):
                body = f"{self.headers['Host']} {self.path}".encode()
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *a):
                pass
        site = HTTPServer(("127.0.0.1", 0), Site)
        threading.Thread(target=site.serve_forever, daemon=True).start()
        self.addCleanup(site.server_close)
        self.addCleanup(site.shutdown)
        reached = []

        def connect(address, timeout):
            reached.append(address)
            return socket.create_connection(site.server_address, timeout)
        session = exam_mode.ExamSession("T", ["exam.example"], time.time() + 60, connect=connect)
        self.addCleanup(session.stop)

        def get(url, host=None):
            conn = http.client.HTTPConnection("127.0.0.1", session.port, timeout=5)
            conn.request("GET", url, headers={"Host": host} if host else {})
            resp = conn.getresponse()
            out = resp.status, resp.read()
            conn.close()
            return out
        self.assertEqual(get("http://exam.example/q?a=1"), (200, b"exam.example /q?a=1"))
        self.assertEqual(get("http://exam.example/", "evil.example")[1], b"exam.example /")
        for url in ("http://evil.example/", "http://exam.example.evil.com/", "http://exam.example:22/", "http://exam.example@evil.example/"):
            self.assertEqual(get(url)[0], 403, url)
        tunnel = http.client.HTTPConnection("127.0.0.1", session.port, timeout=5)
        tunnel.set_tunnel("www.exam.example", 443)
        tunnel.request("GET", "/inside")
        self.assertIn(b"/inside", tunnel.getresponse().read())
        tunnel.close()
        blocked = http.client.HTTPConnection("127.0.0.1", session.port, timeout=5)
        blocked.set_tunnel("evil.example", 443)
        with self.assertRaises(OSError):
            blocked.request("GET", "/")
        blocked.close()
        self.assertEqual({a[0] for a in reached}, {"exam.example", "www.exam.example"})
        self.assertEqual(session.status()["blocked_attempts"], 5)

    def test_domains_and_firewall(self):
        for bad in ("*", "a b.example", "localhost", "127.0.0.1", "-a.example", ""):
            with self.assertRaises(ValueError):
                exam_mode.check_domain(bad)
        rules = exam_mode.firewall_rules("halal-exam")
        self.assertIn("policy drop", rules)
        with self.assertRaises(ValueError):
            exam_mode.firewall_rules('x" accept')


class TestCurriculum(unittest.TestCase):
    def test_courses_cover_their_subject_once(self):
        juz = curriculum.build("memorize-juz", 24)
        refs = [(p["surah"], a) for l in juz["lessons"] for p in l["passages"] for a in range(p["from"], p["to"] + 1)]
        self.assertEqual(len(refs), 564)
        self.assertEqual(len(set(refs)), 564)
        self.assertEqual(refs[0], (114, 1))
        reading = curriculum.build("read-quran", 30)["lessons"]
        self.assertEqual((reading[0]["from"], reading[-1]["to"]), ("1:1", "114:6"))
        self.assertEqual(sum(l["pages"][1] - l["pages"][0] + 1 for l in reading), 604)
        rules = [r for l in curriculum.build("tajweed")["lessons"] for r in l["rules"]]
        self.assertTrue(rules and all(r["examples"] and r["name_ar"] for r in rules))
        self.assertEqual(sum(len(l["hadiths"]) for l in curriculum.build("hadith")["lessons"]), 60)
        for bad in (("x", 1), ("tajweed", 500)):
            with self.assertRaises(ValueError):
                curriculum.build(*bad)


@unittest.skipUnless(shutil.which("openssl"), "needs openssl to sign test tokens")
class TestLti(ServerCase):
    @classmethod
    def setUpClass(cls):
        cls.keys = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.keys.cleanup)
        for name in ("good", "evil"):
            subprocess.run(["openssl", "genrsa", "-out", os.path.join(cls.keys.name, name), "2048"], check=True, capture_output=True)
        modulus = subprocess.run(["openssl", "rsa", "-in", os.path.join(cls.keys.name, "good"), "-noout", "-modulus"], check=True, capture_output=True, text=True).stdout
        cls.jwk = {"kty": "RSA", "kid": "k1", "e": "AQAB", "n": cls.b64(bytes.fromhex(modulus.strip().split("=")[1]))}

    @staticmethod
    def b64(data):
        return base64.urlsafe_b64encode(data).rstrip(b"=").decode()

    def token(self, claims, key="good", header=None):
        text = ".".join(self.b64(json.dumps(x).encode()) for x in (header or {"alg": "RS256", "kid": "k1"}, claims))
        sig = subprocess.run(["openssl", "dgst", "-sha256", "-sign", os.path.join(self.keys.name, key)], input=text.encode(), check=True, capture_output=True).stdout
        return f"{text}.{self.b64(sig)}"

    def setUp(self):
        super().setUp()
        self.cls = self.ok(self.admin, "POST", "/classes", {"name": "5A", "teacher": "ustaz"})["id"]
        self.ok(self.admin, "POST", "/lti/platforms", {"issuer": "https://lms.example", "client_id": "c1", "deployment": "d1", "auth_url": "https://lms.example/auth", "jwks": {"keys": [self.jwk]}})
        self.ok(self.admin, "POST", "/lti/contexts", {"context_id": "course-7", "class_id": self.cls})

    def begin(self):
        status, headers, _ = self.raw("GET", "/lti/login?" + urlencode({"iss": "https://lms.example", "client_id": "c1", "login_hint": "u"}))
        self.assertEqual(status, 302)
        query = {k: v[0] for k, v in parse_qs(urlsplit(headers["Location"]).query).items()}
        self.assertEqual(headers["Set-Cookie"].split(";")[0], f"lti_state={query['state']}")
        return query

    def claims(self, query, **changes):
        c = lti.CLAIM
        return {"iss": "https://lms.example", "aud": "c1", "sub": "user-1", "name": "Student", "iat": time.time(), "exp": time.time() + 60, "nonce": query["nonce"], c + "deployment_id": "d1",
                c + "version": "1.3.0", c + "message_type": "LtiResourceLinkRequest", c + "context": {"id": "course-7"},
                c + "roles": ["http://purl.imsglobal.org/vocab/lis/v2/membership#Learner"], **changes}

    def launch(self, token, state, cookie=None):
        status, _, data = self.raw("POST", "/lti/launch", urlencode({"id_token": token, "state": state}).encode(), {"Cookie": f"lti_state={state if cookie is None else cookie}"})
        return status, json.loads(data)

    def test_launch_signs_the_student_in(self):
        q = self.begin()
        token = self.token(self.claims(q))
        status, answer = self.launch(token, q["state"])
        self.assertEqual(status, 200, answer)
        self.assertEqual(self.ok(answer["token"], "GET", "/classes")["classes"][0]["name"], "5A")
        self.assertEqual(self.launch(token, q["state"])[0], 403)  # once only

    def test_bad_launches(self):
        teacher = {lti.CLAIM + "roles": ["http://purl.imsglobal.org/vocab/lis/v2/membership#Instructor"]}
        for changes in ({"aud": "c2"}, {"iss": "https://x.example"}, {"exp": time.time() - 100}, {"nonce": "x"}, {lti.CLAIM + "deployment_id": "d2"}, {lti.CLAIM + "version": "1.1"},
                        {"aud": ["c1", "c2"]}, {lti.CLAIM + "context": {"id": "other"}}, {"exp": "soon"}, teacher):
            q = self.begin()
            self.assertEqual(self.launch(self.token(self.claims(q, **changes)), q["state"])[0], 403, changes)
        q = self.begin()
        self.assertEqual(self.launch(self.token(self.claims(q), key="evil"), q["state"])[0], 403)
        q = self.begin()
        none = self.token(self.claims(q), header={"alg": "none"})
        self.assertEqual(self.launch(none.rsplit(".", 1)[0] + ".", q["state"])[0], 403)
        q = self.begin()
        self.assertEqual(self.launch(self.token(self.claims(q)), q["state"], cookie="other")[0], 403)

    def test_signature_check_matches_openssl(self):
        token = self.token({"a": 1})
        signed, _, sig = token.rpartition(".")
        raw = base64.urlsafe_b64decode(sig + "==")
        self.assertTrue(lti.verify_rs256(signed.encode(), raw, self.jwk))
        self.assertFalse(lti.verify_rs256(signed.encode() + b"x", raw, self.jwk))
        self.assertFalse(lti.verify_rs256(signed.encode(), raw[:-1] + bytes([raw[-1] ^ 1]), self.jwk))
        self.assertFalse(lti.verify_rs256(signed.encode(), b"\0" + raw, self.jwk))


if __name__ == "__main__":
    unittest.main()
