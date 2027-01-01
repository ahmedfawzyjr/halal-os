#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Halal OS Specialized Editions Policy & Compliance Engine
Supports Enterprise Edition (MDM/RBAC/Audit) & Education Edition (Classroom/Exam Lock).
"""

import json
import os
import urllib.parse
from typing import Dict, List

EDITIONS_DIR = os.path.dirname(os.path.abspath(__file__))


def load_edition_policy(edition: str) -> Dict[str, object]:
    name = (edition or "").strip().lower()
    path = os.path.join(EDITIONS_DIR, name, "policy.json")
    if not name.isalpha() or not os.path.isfile(path):
        raise FileNotFoundError(f"Unknown edition policy: {edition}")
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def evaluate_compliance(policy: Dict[str, object], device_state: Dict[str, object]) -> Dict[str, object]:
    """
    Evaluate a device posture dictionary against an edition's security_baseline.
    A value of None means the device could not find out. Such a check is listed in
    `unknown_checks`, and a device with one is not reported as compliant.
    """
    base = policy.get("security_baseline", {})

    def state(key: str, missing: object) -> object:
        return device_state[key] if key in device_state else missing

    # (check, is it required, posture key, value when the key is absent, test)
    table = [
        ("disk_encryption_luks", base.get("require_disk_encryption_luks"), "luks_enabled", False, bool),
        ("secure_boot", base.get("require_secure_boot"), "secure_boot", False, bool),
        ("mfa_enforced", base.get("require_mfa"), "mfa_enabled", False, bool),
        ("pbkdf2_strength", True, "pbkdf2_iterations", 0, lambda v: int(v) >= int(base.get("min_pbkdf2_iterations", 100000))),
        ("zero_telemetry", base.get("telemetry_disabled_by_default"), "telemetry_enabled", False, lambda v: not v),
        ("audit_retention", True, "audit_retention_days", 0, lambda v: int(v) >= int(base.get("audit_retention_days", 90))),
        ("signed_packages_only", not base.get("allow_unsigned_packages", False), "unsigned_packages_allowed", False, lambda v: not v),
    ]
    passed: List[str] = []
    failed: List[str] = []
    unknown: List[str] = []
    for name, required, key, missing, test in table:
        value = state(key, missing)
        if required and value is None:
            unknown.append(name)
        elif not required or test(value):
            passed.append(name)
        else:
            failed.append(name)
    score = round(100.0 * len(passed) / len(table), 1)
    return {
        "edition": policy.get("edition"),
        "compliant": not failed and not unknown,
        "score_pct": score,
        "passed_checks": passed,
        "failed_checks": failed,
        "unknown_checks": unknown,
    }


def check_rbac(policy: Dict[str, object], role: str, permission: str) -> bool:
    rbac = policy.get("rbac", {})
    perms: List[str] = rbac.get(role, []) if isinstance(rbac, dict) else []
    return permission in perms or "*" in perms


def check_exam_url(policy: Dict[str, object], raw_url: str) -> Dict[str, object]:
    """Enforce strict allowlist-only browsing during Education Edition Exam Lock."""
    exam = policy.get("exam_lock", {})
    if not exam.get("enabled", False):
        return {"allowed": True, "reason": "Exam Lock disabled"}
    url = raw_url if "://" in raw_url else f"https://{raw_url}"
    host = (urllib.parse.urlparse(url).hostname or "").lower().rstrip(".")
    allowed_domains = [d.lower().rstrip(".") for d in exam.get("allowed_domains", [])]
    for dom in allowed_domains:
        if host == dom or host.endswith(f".{dom}"):
            return {"allowed": True, "host": host, "reason": f"Matched exam allowlist '{dom}'"}
    return {"allowed": False, "host": host, "reason": "Blocked by Education Exam Lock allowlist"}
