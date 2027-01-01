#!/usr/bin/env python3
"""Refreshes browser/lists from the StevenBlack hosts project (MIT), one domain per line.

Usage: vendor_filter_lists.py [commit]
"""
import re
import sys
import urllib.request
from pathlib import Path

LISTS = {"gambling": "gambling-only", "adult": "porn-only", "trackers": None}
OUT = Path(__file__).resolve().parent.parent / "browser" / "lists"


def domains(commit: str, alternate: "str | None") -> "set[str]":
    path = f"alternates/{alternate}/hosts" if alternate else "hosts"
    with urllib.request.urlopen(f"https://raw.githubusercontent.com/StevenBlack/hosts/{commit}/{path}", timeout=60) as reply:
        text = reply.read().decode("utf-8")
    found = {m.group(1).lower().removeprefix("www.") for m in re.finditer(r"^0\.0\.0\.0 +([\w.-]+)", text, re.M)}
    return {d for d in found if "." in d and not re.fullmatch(r"[\d.]+", d)}


def smallest(names: "set[str]") -> "list[str]":
    """A domain covers its subdomains, so those need no line of their own."""
    def covered(name: str) -> bool:
        parts = name.split(".")
        return any(".".join(parts[i:]) in names for i in range(1, len(parts) - 1))
    return sorted(n for n in names if not covered(n))


def main() -> None:
    commit = sys.argv[1] if len(sys.argv) > 1 else "master"
    OUT.mkdir(exist_ok=True)
    for name, alternate in LISTS.items():
        rows = smallest(domains(commit, alternate))
        (OUT / f"{name}.txt").write_text(f"# StevenBlack/hosts {commit}, MIT license\n" + "\n".join(rows) + "\n", encoding="utf-8")
        print(f"{name}: {len(rows)} domains")


if __name__ == "__main__":
    main()
