#!/bin/bash
# Halal OS Hardened Chromium Builder (uses args.gn + managed policy + Safa native messaging host)
# Safe by default: runs in --dry-run mode unless --apply --chromium-src <dir> is passed.

set -euo pipefail

MODE="dry-run"
SRC=""
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
POLICY_DIR="$(cd "$SCRIPT_DIR/../chromium-policy" && pwd)"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --apply) MODE="apply"; shift ;;
    --dry-run) MODE="dry-run"; shift ;;
    --chromium-src) SRC="$2"; shift 2 ;;
    *) echo "Unknown flag: $1" >&2; exit 1 ;;
  esac
done

run_cmd() {
  if [[ "$MODE" == "apply" ]]; then
    "$@"
  else
    echo "[DRY-RUN] $*"
  fi
}

if [[ -z "$SRC" ]]; then
  echo "Usage: $0 --chromium-src /path/to/chromium/src [--dry-run | --apply]"
  exit 1
fi

echo "=== Halal OS Chromium Build Pipeline ($MODE) ==="
run_cmd mkdir -p "$SRC/out/Halal"
run_cmd cp "$SCRIPT_DIR/args.gn" "$SRC/out/Halal/args.gn"
run_cmd bash -c "cd '$SRC' && gn gen out/Halal"
run_cmd ninja -C "$SRC/out/Halal" chrome
run_cmd sudo install -Dm644 "$POLICY_DIR/halal_managed_policies.json" /etc/chromium/policies/managed/halal_os.json
run_cmd sudo install -Dm644 "$POLICY_DIR/org.halalos.safa.json" /etc/chromium/native-messaging-hosts/org.halalos.safa.json
echo "Done ($MODE)."
