#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Agent on a managed Halal OS device. It enrols once, then fetches the signed
policy, reports the security state and runs the two known commands.

    python3 device_agent.py enrol --server https://manage.example --token TOKEN
    python3 device_agent.py run

Files in the state folder:
  device.json      address, device id and key (only readable by the agent)
  policy.json      the signed policy as received
  effective.json   the checked policy, readable by the desktop
  activity.json    exactly what was reported about app use, readable by the student
"""

import argparse
import json
import os
import re
import shutil
import secrets
import ssl
import subprocess
import time
import urllib.error
import urllib.request
from datetime import datetime
from glob import glob
from typing import Dict, List, Optional
from urllib.parse import urlsplit

import signing
from exam_mode import ExamSession


class ServerError(Exception):
    """The server could not be reached or refused the request."""


def _read(path: str) -> Optional[str]:
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            return f.read()
    except OSError:
        return None


# --- Security state ---------------------------------------------------------------------
def collect_posture(root: str = "/") -> Dict[str, object]:
    """What this machine can find out about itself. None means "could not find out", never a guess."""
    at = lambda *parts: os.path.join(root, *parts)
    posture: Dict[str, object] = {}

    devices = glob(at("sys/block/dm-*"))
    if os.path.isdir(at("sys/block")):
        posture["luks_enabled"] = any((_read(os.path.join(d, "dm/uuid")) or "").startswith("CRYPT-LUKS") for d in devices)
    else:
        posture["luks_enabled"] = None

    posture["secure_boot"] = None
    variables = glob(at("sys/firmware/efi/efivars/SecureBoot-*"))
    if variables:
        try:
            with open(variables[0], "rb") as f:
                posture["secure_boot"] = f.read()[-1:] == b"\x01"
        except OSError:
            pass
    elif os.path.isdir(at("sys")) and not os.path.isdir(at("sys/firmware/efi")):
        posture["secure_boot"] = False  # started without UEFI, so there is no secure boot

    pam = [_read(p) for p in glob(at("etc/pam.d/*"))]
    known = [t for t in pam if t is not None]
    posture["mfa_enabled"] = any(re.search(r"^\s*auth\s.*pam_(u2f|google_authenticator|oath|yubico)\.so", t, re.M) for t in known) if known else None

    # Rounds of the login hash are in /etc/shadow, which needs root; yescrypt has no PBKDF2 count at all.
    posture["pbkdf2_iterations"] = None
    services = at("etc/systemd/system")
    wants = glob(os.path.join(services, "*.wants")) if os.path.isdir(services) else []
    reporters = ("whoopsie.service", "apport.service", "popularity-contest.timer", "ubuntu-report.service")
    posture["telemetry_enabled"] = any(os.path.lexists(os.path.join(w, r)) for w in wants for r in reporters) if wants else None

    journal = "\n".join(_read(p) or "" for p in [at("etc/systemd/journald.conf"), *sorted(glob(at("etc/systemd/journald.conf.d/*.conf")))])
    limits = re.findall(r"^\s*MaxRetentionSec\s*=\s*(\d+)\s*(year|month|week|day|h|m|s|)\s*$", journal, re.M)
    unit = {"year": 365, "month": 30, "week": 7, "day": 1, "h": 1 / 24, "m": 1 / 1440, "s": 1 / 86400, "": 1 / 86400}
    posture["audit_retention_days"] = int(int(limits[-1][0]) * unit[limits[-1][1]]) if limits and int(limits[-1][0]) else None

    apt = [_read(p) or "" for p in glob(at("etc/apt/sources.list")) + glob(at("etc/apt/sources.list.d/*")) + glob(at("etc/apt/apt.conf.d/*"))]
    loose = r"(?im)^(?!\s*(#|//)).*(\[[^\]]*trusted=yes|^\s*Trusted:\s*yes|AllowUnauthenticated\s+\"?(true|1|yes)|AllowInsecureRepositories\s+\"?(true|1|yes))"
    posture["unsigned_packages_allowed"] = any(re.search(loose, t) for t in apt) if apt else None
    return posture


# --- Agent ---------------------------------------------------------------------------------
class Agent:
    def __init__(self, state_dir: str, ca_file: str = ""):
        self.dir = state_dir
        os.makedirs(state_dir, mode=0o755, exist_ok=True)
        self._tls = ssl.create_default_context(cafile=ca_file or None)
        self.exam: Optional[ExamSession] = None
        self._minutes: Dict[str, int] = {}
        self._day = ""

    def _path(self, name: str) -> str:
        return os.path.join(self.dir, name)

    def _save(self, name: str, value: object, mode: int) -> None:
        temporary = self._path(name + ".new")
        if os.path.exists(temporary):
            os.unlink(temporary)
        with open(os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL, mode), "w", encoding="utf-8") as f:
            json.dump(value, f, ensure_ascii=False)
        os.replace(temporary, self._path(name))

    def _load(self, name: str) -> Dict[str, object]:
        text = _read(self._path(name))
        return json.loads(text) if text else {}

    def _send(self, server: str, method: str, path: str, body: bytes, headers: Dict[str, str]):
        parts = urlsplit(server)
        if parts.scheme != "https" and not (parts.scheme == "http" and parts.hostname in ("127.0.0.1", "localhost", "::1")):
            raise ServerError("the server address must start with https://")
        req = urllib.request.Request(server.rstrip("/") + path, data=body if method == "POST" else None, method=method, headers={"Content-Type": "application/json", **headers})
        try:
            with urllib.request.urlopen(req, timeout=20, context=self._tls) as resp:
                return resp.status, resp.read(), resp.headers.get("X-Signature", "")
        except urllib.error.HTTPError as e:
            with e:
                return e.code, e.read(), e.headers.get("X-Signature", "")
        except OSError as e:
            raise ServerError(f"the server did not answer: {e}") from e

    def enrol(self, server: str, token: str) -> Dict[str, object]:
        if self._load("device.json"):
            raise ServerError("this device is already enrolled")
        status, body, _ = self._send(server, "POST", "/device/enrol", json.dumps({"token": token}).encode(), {})
        answer = json.loads(body)
        if status != 200:
            raise ServerError(str(answer.get("error", status)))
        self._save("device.json", {**answer, "server": server}, 0o600)
        return {k: answer[k] for k in ("device", "name", "ownership")}

    def call(self, method: str, path: str, payload: Optional[Dict[str, object]] = None) -> Dict[str, object]:
        """A signed request. The answer must carry the server's signature for this very request."""
        me = self._load("device.json")
        if not me:
            raise ServerError("this device is not enrolled")
        body = json.dumps(payload).encode("utf-8") if payload is not None else b""
        stamp, nonce = str(int(time.time())), secrets.token_hex(16)
        signature = signing.request_signature(str(me["key"]), method, path, stamp, nonce, body)
        status, data, answer_signature = self._send(str(me["server"]), method, path, body, {"X-Device": str(me["device"]), "X-Timestamp": stamp, "X-Nonce": nonce, "X-Signature": signature})
        if not secrets.compare_digest(signing.response_signature(str(me["key"]), nonce, status, data), answer_signature):
            if status in (401, 403):
                raise ServerError("the server does not accept this device")
            raise signing.BadSignature("the answer is not signed by the server")
        answer = json.loads(data)
        if status != 200:
            raise ServerError(str(answer.get("error", status)))
        return answer

    # --- Policy --------------------------------------------------------------------------
    def policy(self) -> Dict[str, object]:
        """The policy in force, checked again each time it is read from disk."""
        signed, me = self._load("policy.json"), self._load("device.json")
        return signing.open_policy(str(me["key"]), str(me["device"]), signed) if signed and me else {}

    def update_policy(self) -> Dict[str, object]:
        me, old = self._load("device.json"), self._load("policy.json")
        signed = self.call("GET", "/device/policy")
        policy = signing.open_policy(str(me["key"]), str(me["device"]), signed, int(old.get("serial", 0)))
        self._save("policy.json", signed, 0o600)
        self._save("effective.json", {"serial": signed["serial"], **policy}, 0o644)
        self._apply_exam(policy.get("exam"))
        return policy

    def _apply_exam(self, exam: Optional[Dict[str, object]]) -> None:
        running = self.exam
        if running and (not exam or running.domains != exam["domains"] or running.ends_at != exam["ends_at"]):
            running.stop()
            self.exam = running = None
        if exam and not running and float(exam["ends_at"]) > time.time():
            self.exam = ExamSession(str(exam["title"]), list(exam["domains"]), float(exam["ends_at"]))
        self._save("exam.json", self.exam.status() if self.exam else {"active": False}, 0o644)

    def install_packages(self) -> Dict[str, object]:
        """Installs missing packages of the profile with apt-get, which checks their signatures. Needs root."""
        wanted = [str(p) for p in self.policy().get("packages", [])]
        if any(not re.fullmatch(r"[a-z0-9][a-z0-9+.\-]{1,99}", p) for p in wanted):
            raise signing.BadSignature("invalid package name in the policy")
        query, apt = shutil.which("dpkg-query"), shutil.which("apt-get")
        if not query or not apt:
            return {"wanted": wanted, "installed": [], "error": "this is not a Debian system"}
        missing = []
        for name in wanted:
            done = subprocess.run([query, "-W", "-f=${Status}", name], capture_output=True, text=True, check=False)
            if "install ok installed" not in done.stdout:
                missing.append(name)
        if not missing:
            return {"wanted": wanted, "installed": [], "error": None}
        done = subprocess.run([apt, "install", "-y", "--no-install-recommends", "--", *missing], capture_output=True, text=True, timeout=3600, check=False,
                              env={**os.environ, "DEBIAN_FRONTEND": "noninteractive"})
        return {"wanted": wanted, "installed": missing if done.returncode == 0 else [], "error": done.stderr.strip()[-500:] if done.returncode else None}

    # --- Reports and commands -----------------------------------------------------------------
    def report(self) -> Dict[str, object]:
        return self.call("POST", "/device/report", {"posture": collect_posture(), "serial": int(self._load("policy.json").get("serial", 0))})

    def run_commands(self) -> List[Dict[str, object]]:
        results = []
        for item in self.call("GET", "/device/commands")["commands"]:
            if item["command"] == "report":
                self.report()
                ok, output = True, "reported"
            elif item["command"] == "lock_session":
                binary = shutil.which("loginctl")
                done = subprocess.run([binary, "lock-sessions"], capture_output=True, text=True, timeout=15, check=False) if binary else None
                ok, output = (done.returncode == 0, done.stderr.strip()) if done else (False, "loginctl is not installed")
            else:
                ok, output = False, "unknown command"
            self.call("POST", "/device/commands", {"id": item["id"], "ok": ok, "output": output})
            results.append({"command": item["command"], "ok": ok})
        return results

    # --- Activity of school devices ----------------------------------------------------------------
    def sample_activity(self, now: Optional[datetime] = None, proc: str = "/proc") -> Dict[str, int]:
        """Call once a minute. Counts listed programs that are running; reads nothing else about them."""
        policy = self.policy()
        rules = (policy.get("policy") or {}).get("activity") or {}
        now = now or datetime.now()
        start, end = rules.get("hours", [8, 15])
        if policy.get("ownership") != "school" or not rules.get("enabled") or now.weekday() in rules.get("days_off", []) or not start <= now.hour < end:
            return {}
        day = now.date().isoformat()
        if day != self._day:
            saved = self._load("activity.json")
            self._day, self._minutes = day, dict(saved["minutes"]) if saved.get("day") == day else {}
        running = {(_read(p) or "").strip() for p in glob(os.path.join(proc, "[0-9]*/comm"))}
        for program, label in (rules.get("apps") or {}).items():
            if program[:15] in running:  # the kernel cuts names at 15 characters
                self._minutes[label] = self._minutes.get(label, 0) + 1
        self._save("activity.json", {"day": day, "minutes": self._minutes, "notice_en": "Your school sees these minutes, and nothing else, for this school device.",
                                     "notice_ar": "ترى مدرستك هذه الدقائق فقط عن هذا الجهاز المدرسي."}, 0o644)
        return dict(self._minutes)

    def send_activity(self) -> bool:
        saved = self._load("activity.json")
        if not saved.get("minutes") or self._load("device.json").get("ownership") != "school":
            return False
        self.call("POST", "/device/activity", {"day": saved["day"], "minutes": saved["minutes"]})
        return True

    def run(self, every: int = 5) -> None:
        """One pass a minute; contact with the server every `every` minutes. Keeps the last policy while offline."""
        minute = 0
        while True:
            try:
                self.sample_activity()
                if minute % every == 0:
                    self.update_policy()
                    self.run_commands()
                    self.send_activity()
                if minute % 720 == 0:
                    self.install_packages()
                    self.report()
            except (ServerError, signing.BadSignature, ValueError, subprocess.SubprocessError) as e:
                print(f"[agent] {e}", flush=True)
            if self.exam:
                self._save("exam.json", self.exam.status(), 0o644)
            minute += 1
            time.sleep(60)


def main() -> None:
    parser = argparse.ArgumentParser(description="Halal OS device agent")
    parser.add_argument("--state", default="/var/lib/halal-os/agent")
    parser.add_argument("--ca-file", default="", help="certificate of the organisation's own authority")
    sub = parser.add_subparsers(dest="action", required=True)
    enrol = sub.add_parser("enrol")
    enrol.add_argument("--server", required=True)
    enrol.add_argument("--token", required=True)
    sub.add_parser("run")
    sub.add_parser("posture")
    args = parser.parse_args()
    agent = Agent(args.state, args.ca_file) if args.action != "posture" else None
    if args.action == "posture":
        print(json.dumps(collect_posture(), indent=2))
    elif args.action == "enrol":
        print(json.dumps(agent.enrol(args.server, args.token)))
    else:
        agent.run()


if __name__ == "__main__":
    main()
