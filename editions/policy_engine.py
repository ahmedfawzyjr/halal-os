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
    if not os.path.isfile(path):
        raise FileNotFoundError(f"Unknown edition policy: {edition}")
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def evaluate_compliance(policy: Dict[str, object], device_state: Dict[str, object]) -> Dict[str, object]:
    """Evaluate a device posture dictionary against an edition's security_baseline."""
    base = policy.get("security_baseline", {})
    checks = [
        ("disk_encryption_luks", not base.get("require_disk_encryption_luks") or bool(device_state.get("luks_enabled"))),
        ("secure_boot", not base.get("require_secure_boot") or bool(device_state.get("secure_boot"))),
        ("mfa_enforced", not base.get("require_mfa") or bool(device_state.get("mfa_enabled"))),
        ("pbkdf2_strength", int(device_state.get("pbkdf2_iterations", 0)) >= int(base.get("min_pbkdf2_iterations", 100000))),
        ("zero_telemetry", not base.get("telemetry_disabled_by_default") or not bool(device_state.get("telemetry_enabled", False))),
        ("audit_retention", int(device_state.get("audit_retention_days", 0)) >= int(base.get("audit_retention_days", 90))),
        ("signed_packages_only", base.get("allow_unsigned_packages", False) or not bool(device_state.get("unsigned_packages_allowed", False))),
    ]
    passed = [name for name, ok in checks if ok]
    failed = [name for name, ok in checks if not ok]
    score = round(100.0 * len(passed) / max(1, len(checks)), 1)
    return {
        "edition": policy.get("edition"),
        "compliant": len(failed) == 0,
        "score_pct": score,
        "passed_checks": passed,
        "failed_checks": failed,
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
