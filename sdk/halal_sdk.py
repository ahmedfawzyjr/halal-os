#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Halal OS Official App Developer SDK (sdk/halal_sdk.py)
Pure Python 3.12 stdlib CLI for scaffolding, validating, and preparing
Halal Store submissions conforming to halalpkg + halal-runtime policies.
"""

import argparse
import hashlib
import json
import os
import re
import sys
from typing import Dict, List

FORBIDDEN_CAPS = {"cap_sys_admin", "cap_sys_ptrace", "raw_socket", "kernel_module"}
BLOCKED_TELEMETRY = ("google-analytics.com", "doubleclick.net", "telemetry.microsoft.com", "analytics.tiktok.com")
SECRET_RE = re.compile(r"(?i)(api[_-]?key|secret|password)\s*[:=]\s*['\"][^'\"]{8,}['\"]")
HTTP_RE = re.compile(r"http://(?!127\.0\.0\.1|localhost)")


def compute_tree_sha256(project_dir: str) -> str:
    h = hashlib.sha256()
    for root, dirs, files in os.walk(project_dir):
        dirs.sort()
        for fname in sorted(files):
            if fname.endswith(".pyc") or "__pycache__" in root:
                continue
            fpath = os.path.join(root, fname)
            rel = os.path.relpath(fpath, project_dir).replace("\\", "/")
            h.update(rel.encode("utf-8"))
            with open(fpath, "rb") as f:
                h.update(f.read())
    return h.hexdigest()


def scaffold_app(
    out_dir: str,
    app_id: str,
    name: str,
    version: str = "1.0.0",
    category: str = "Islamic Suite",
) -> Dict[str, object]:
    os.makedirs(out_dir, exist_ok=True)
    pkg_manifest = {
        "id": app_id,
        "name": name,
        "version": version,
        "category": category,
        "description": f"{name} — built with Halal OS Developer SDK",
        "depends": [],
        "conflicts": [],
    }
    rt_manifest = {
        "app_id": app_id,
        "version": version,
        "entrypoint": "python3",
        "args": ["app.py"],
        "capabilities": ["local_storage"],
        "env_allowlist": ["LANG"],
        "resource_limits": {
            "max_memory_mb": 256,
            "max_cpu_pct": 50,
            "max_open_files": 128,
            "network_mode": "none",
        },
        "read_only_paths": ["/usr"],
        "writable_paths": [f"/tmp/{app_id}"],
        "run_as_root": False,
    }
    starter_py = (
        "#!/usr/bin/env python3\n"
        f'"""Entrypoint for {name} ({app_id})"""\n\n'
        "def main() -> None:\n"
        f'    print("Bismillah — running {name} v{version} inside Halal OS")\n\n'
        'if __name__ == "__main__":\n'
        "    main()\n"
    )
    readme = f"# {name}\n\nPackage ID: `{app_id}` | Version: `{version}` | Category: `{category}`\n"

    with open(os.path.join(out_dir, "manifest.json"), "w", encoding="utf-8") as f:
        json.dump(pkg_manifest, f, indent=2)
    with open(os.path.join(out_dir, "runtime.manifest.json"), "w", encoding="utf-8") as f:
        json.dump(rt_manifest, f, indent=2)
    with open(os.path.join(out_dir, "app.py"), "w", encoding="utf-8") as f:
        f.write(starter_py)
    with open(os.path.join(out_dir, "README.md"), "w", encoding="utf-8") as f:
        f.write(readme)

    return {"created": out_dir, "manifest": pkg_manifest, "runtime_manifest": rt_manifest}


def validate_project(project_dir: str) -> Dict[str, object]:
    errors: List[str] = []
    warnings: List[str] = []

    mp = os.path.join(project_dir, "manifest.json")
    rp = os.path.join(project_dir, "runtime.manifest.json")
    if not os.path.isfile(mp):
        errors.append("Missing manifest.json")
    if not os.path.isfile(rp):
        errors.append("Missing runtime.manifest.json")

    if os.path.isfile(mp):
        try:
            with open(mp, encoding="utf-8") as f:
                m = json.load(f)
            for key in ("id", "name", "version", "category"):
                if not str(m.get(key, "")).strip():
                    errors.append(f"manifest.json missing required field: {key}")
        except Exception as e:
            errors.append(f"Invalid manifest.json: {e}")

    if os.path.isfile(rp):
        try:
            with open(rp, encoding="utf-8") as f:
                rt = json.load(f)
            if rt.get("run_as_root"):
                errors.append("runtime.manifest.json must set run_as_root=false")
            for cap in rt.get("capabilities", []):
                if str(cap).lower() in FORBIDDEN_CAPS:
                    errors.append(f"Forbidden capability requested: {cap}")
            for ek in rt.get("env_allowlist", []):
                if str(ek).upper().startswith(("TELEMETRY_", "TRACKING_", "ANALYTICS_")):
                    errors.append(f"Blocked telemetry env var: {ek}")
            mem = rt.get("resource_limits", {}).get("max_memory_mb", 0)
            if not (1 <= int(mem) <= 4096):
                errors.append(f"max_memory_mb out of bounds: {mem}")
        except Exception as e:
            errors.append(f"Invalid runtime.manifest.json: {e}")

    # Static privacy & safety scan of source files
    for root, dirs, files in os.walk(project_dir):
        dirs.sort()
        for fname in sorted(files):
            if fname.endswith((".py", ".js", ".ts", ".rs", ".go", ".json")):
                fpath = os.path.join(root, fname)
                try:
                    with open(fpath, encoding="utf-8", errors="ignore") as f:
                        txt = f.read()
                except Exception:
                    continue
                for dom in BLOCKED_TELEMETRY:
                    if dom in txt.lower():
                        errors.append(f"Blocked telemetry domain '{dom}' found in {fname}")
                if SECRET_RE.search(txt):
                    errors.append(f"Possible hardcoded secret found in {fname}")
                if HTTP_RE.search(txt):
                    warnings.append(f"Non-local cleartext http:// URL found in {fname}")

    return {
        "valid": len(errors) == 0,
        "errors": errors,
        "warnings": warnings,
        "sha256_tree": compute_tree_sha256(project_dir) if os.path.isdir(project_dir) else "",
    }


def generate_store_submission(project_dir: str) -> Dict[str, object]:
    report = validate_project(project_dir)
    if not report["valid"]:
        raise ValueError(f"Project failed validation: {report['errors']}")
    with open(os.path.join(project_dir, "manifest.json"), encoding="utf-8") as f:
        m = json.load(f)
    with open(os.path.join(project_dir, "runtime.manifest.json"), encoding="utf-8") as f:
        rt = json.load(f)
    slug = str(m["id"]).replace(".", "-").lower()
    return {
        "slug": slug,
        "name": m["name"],
        "version": m["version"],
        "category": m["category"],
        "permissions": rt.get("capabilities", []),
        "hash": report["sha256_tree"],
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Halal OS Developer SDK CLI")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_init = sub.add_parser("init", help="Scaffold a new Halal OS app project")
    p_init.add_argument("dir")
    p_init.add_argument("--id", required=True)
    p_init.add_argument("--name", required=True)
    p_init.add_argument("--version", default="1.0.0")
    p_init.add_argument("--category", default="Islamic Suite")

    p_val = sub.add_parser("validate", help="Validate project manifests and privacy rules")
    p_val.add_argument("dir")

    p_sub = sub.add_parser("submission", help="Generate Halal Store submission JSON")
    p_sub.add_argument("dir")

    args = parser.parse_args()
    if args.cmd == "init":
        print(json.dumps(scaffold_app(args.dir, args.id, args.name, args.version, args.category), indent=2))
        return 0
    if args.cmd == "validate":
        rep = validate_project(args.dir)
        print(json.dumps(rep, indent=2))
        return 0 if rep["valid"] else 2
    if args.cmd == "submission":
        print(json.dumps(generate_store_submission(args.dir), indent=2))
        return 0
    return 1


if __name__ == "__main__":
    sys.exit(main())
