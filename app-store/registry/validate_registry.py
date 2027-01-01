#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Halal Store Community App Registry Validator (pure Python stdlib)."""

import json
import os
import re
import sys
from typing import Dict, List

ALLOWED_LICENSES = {"MIT", "Apache-2.0", "GPLv2+", "GPLv3", "AGPLv3", "MPL-2.0", "BSD-3-Clause", "LGPL-3.0"}
ALLOWED_CATEGORIES = {
    "Islamic Suite", "Productivity", "Development", "Media & Design",
    "Communication", "Privacy & Security", "Education", "Finance",
    "System Tools", "AI & Productivity", "Internet & Security",
}
FORBIDDEN_PERMS = {"cap_sys_admin", "cap_sys_ptrace", "raw_socket", "kernel_module"}
BLOCKED_DOMAINS = ("google-analytics.com", "doubleclick.net", "telemetry.microsoft.com")
SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9-]{2,48}$")
PACKAGE_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9+._-]{1,120}$")
REQUIRED_FIELDS = (
    "slug", "name", "name_ar", "version", "category", "license",
    "homepage", "source_repo", "source", "permissions", "faith_safety",
)


def validate_manifest(data: Dict[str, object], fname: str = "") -> List[str]:
    errs: List[str] = []
    for k in REQUIRED_FIELDS:
        if k not in data:
            errs.append(f"{fname}: missing required field '{k}'")
    slug = str(data.get("slug", ""))
    if not SLUG_RE.match(slug):
        errs.append(f"{fname}: invalid slug '{slug}'")
    source = data.get("source")
    if not isinstance(source, dict) or source.get("type") not in ("apt", "flatpak") \
            or not PACKAGE_RE.match(str(source.get("package", ""))):
        errs.append(f"{fname}: source must name a Debian (apt) or Flathub (flatpak) package")
    lic = str(data.get("license", ""))
    if lic not in ALLOWED_LICENSES:
        errs.append(f"{fname}: unapproved license '{lic}'")
    cat = str(data.get("category", ""))
    if cat not in ALLOWED_CATEGORIES:
        errs.append(f"{fname}: unknown category '{cat}'")
    for url_key in ("homepage", "source_repo"):
        u = str(data.get(url_key, ""))
        if not u.startswith("https://"):
            errs.append(f"{fname}: {url_key} must use https://")
        for dom in BLOCKED_DOMAINS:
            if dom in u.lower():
                errs.append(f"{fname}: blocked telemetry domain '{dom}' in {url_key}")
    perms = data.get("permissions", [])
    if not isinstance(perms, list):
        errs.append(f"{fname}: permissions must be a list")
    else:
        for p in perms:
            if str(p).lower() in FORBIDDEN_PERMS:
                errs.append(f"{fname}: forbidden permission '{p}'")
    return errs


def validate_registry_dir(apps_dir: str) -> Dict[str, object]:
    if not os.path.isdir(apps_dir):
        return {"valid": False, "count": 0, "errors": [f"Directory not found: {apps_dir}"]}
    seen = set()
    errors: List[str] = []
    count = 0
    for fname in sorted(os.listdir(apps_dir)):
        if not fname.endswith(".json"):
            continue
        count += 1
        fpath = os.path.join(apps_dir, fname)
        try:
            with open(fpath, encoding="utf-8") as f:
                data = json.load(f)
        except Exception as e:
            errors.append(f"{fname}: invalid JSON ({e})")
            continue
        errors.extend(validate_manifest(data, fname))
        slug = str(data.get("slug", ""))
        if slug in seen:
            errors.append(f"{fname}: duplicate slug '{slug}'")
        seen.add(slug)
    return {"valid": len(errors) == 0 and count > 0, "count": count, "errors": errors}


if __name__ == "__main__":
    default_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)), "apps")
    target = sys.argv[1] if len(sys.argv) > 1 else default_dir
    res = validate_registry_dir(target)
    print(json.dumps(res, indent=2, ensure_ascii=False))
    sys.exit(0 if res["valid"] else 2)
