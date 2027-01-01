#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Sign-in check against Active Directory or another LDAP server, through the
OpenLDAP programs ldapwhoami and ldapsearch (package ldap-utils).

The password goes through a private file, never the command line, and the
connection must be encrypted (ldaps:// or StartTLS) with a valid certificate.
"""

import base64
import os
import re
import shutil
import subprocess
from typing import Dict, List, Optional

INVALID_CREDENTIALS = 49


class LdapUnavailable(Exception):
    """The directory could not give an answer. This is not the same as a wrong password."""


def escape_filter(value: str) -> str:
    """RFC 4515."""
    return "".join(f"\\{ord(c):02x}" if c in "\\*()\0" else c for c in value)


class LdapDirectory:
    def __init__(self, url: str, bind_template: str, base_dn: str = "", user_attribute: str = "sAMAccountName", ca_file: str = "", timeout: int = 8):
        """bind_template: '{user}@corp.example' for Active Directory, or 'uid={user},ou=people,dc=corp,dc=example'."""
        match = re.fullmatch(r"(ldaps?)://[A-Za-z0-9.\-]+(:\d{1,5})?/?", url)
        if not match:
            raise ValueError("url must look like ldaps://dc.corp.example")
        if bind_template.count("{user}") != 1:
            raise ValueError("bind_template must contain {user} once")
        if not re.fullmatch(r"[A-Za-z][A-Za-z0-9\-]*", user_attribute):
            raise ValueError("invalid user_attribute")
        if ca_file and not os.path.isfile(ca_file):
            raise ValueError("ca_file does not exist")
        self.url, self.template, self.base_dn, self.attribute = url, bind_template, base_dn, user_attribute
        self.starttls, self.ca_file, self.timeout = match.group(1) == "ldap", ca_file, timeout

    def _run(self, program: str, user: str, password: str, extra: List[str]) -> Optional[str]:
        """Output of the program, or None when the directory refused the password."""
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._\-]{0,63}", user or ""):
            return None
        # An empty password makes an anonymous bind, which servers answer with success.
        if not password or len(password) > 1024 or "\0" in password:
            return None
        binary = shutil.which(program)
        if not binary:
            raise LdapUnavailable(f"{program} is not installed (package ldap-utils)")
        env = {"PATH": os.environ.get("PATH", ""), "LANG": "C.UTF-8", "LDAPTLS_REQCERT": "demand"}
        if self.ca_file:
            env["LDAPTLS_CACERT"] = self.ca_file
        # The password goes through a pipe: never on the disk, and not in the process list.
        receiver, sender = os.pipe()
        try:
            with os.fdopen(sender, "wb") as pipe:
                pipe.write(password.encode("utf-8"))
            command = [binary, "-x", "-H", self.url, "-D", self.template.replace("{user}", user), "-y", f"/dev/fd/{receiver}", "-o", f"nettimeout={self.timeout}"]
            if self.starttls:
                command.append("-ZZ")
            done = subprocess.run(command + extra, capture_output=True, text=True, encoding="utf-8", errors="replace", env=env, timeout=self.timeout * 2, check=False, pass_fds=(receiver,))
        except subprocess.TimeoutExpired as e:
            raise LdapUnavailable("the directory did not answer in time") from e
        finally:
            os.close(receiver)
        if done.returncode == 0:
            return done.stdout
        if done.returncode == INVALID_CREDENTIALS:
            return None
        raise LdapUnavailable(" ".join(done.stderr.split())[:300] or f"{program} ended with {done.returncode}")

    def check_login(self, user: str, password: str) -> bool:
        out = self._run("ldapwhoami", user, password, [])
        # A server that answers "anonymous" did not check anybody.
        return out is not None and bool(out.strip()) and out.strip().lower() != "anonymous"

    def groups(self, user: str, password: str) -> List[str]:
        """Names (CN) of the groups the user is a direct member of."""
        if not self.base_dn:
            return []
        out = self._run("ldapsearch", user, password, ["-LLL", "-o", "ldif-wrap=no", "-b", self.base_dn, f"({self.attribute}={escape_filter(user)})", "memberOf"])
        names = []
        for line in (out or "").splitlines():
            if line.startswith("memberOf:: "):
                value = base64.b64decode(line[11:]).decode("utf-8", "replace")
            elif line.startswith("memberOf: "):
                value = line[10:]
            else:
                continue
            match = re.match(r"(?i)cn=((?:\\.|[^,\\])+)", value)
            if match:
                names.append(re.sub(r"\\(.)", r"\1", match.group(1)))
        return names

    def role(self, user: str, password: str, group_roles: Dict[str, str]) -> Optional[str]:
        """The first role in `group_roles` whose group the user is in; None when sign-in or the lookup gives none."""
        if not self.check_login(user, password):
            return None
        mine = {g.casefold() for g in self.groups(user, password)}
        return next((role for group, role in group_roles.items() if group.casefold() in mine), None)
