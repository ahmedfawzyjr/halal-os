#!/bin/bash
# Halal OS Custom Kernel Builder (halal-kernel)
# Integrates lsm_halal.c, Kconfig, patches, and hardening fragment into a Linux LTS tree.
# Safe by default: runs in --dry-run mode unless --apply --kernel-src <dir> is passed.

set -euo pipefail

MODE="dry-run"
KERNEL_SRC=""
REPO_KERNEL_DIR="$(cd "$(dirname "$0")" && pwd)"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --apply) MODE="apply"; shift ;;
    --dry-run) MODE="dry-run"; shift ;;
    --kernel-src) KERNEL_SRC="$2"; shift 2 ;;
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

if [[ -z "$KERNEL_SRC" ]]; then
  echo "Usage: $0 --kernel-src /path/to/linux-6.x [--dry-run | --apply]"
  exit 1
fi

echo "=== Halal OS Kernel Build Pipeline ($MODE) ==="
run_cmd mkdir -p "$KERNEL_SRC/security/halal"
run_cmd cp "$REPO_KERNEL_DIR/lsm_halal.c" "$REPO_KERNEL_DIR/Kconfig" "$KERNEL_SRC/security/halal/"
run_cmd bash -c "echo 'obj-\$(CONFIG_SECURITY_HALAL) += lsm_halal.o' > '$KERNEL_SRC/security/halal/Makefile'"
run_cmd git -C "$KERNEL_SRC" apply "$REPO_KERNEL_DIR/patches/0001-halal-lsm-integration.patch"
run_cmd bash -c "cd '$KERNEL_SRC' && ./scripts/kconfig/merge_config.sh .config '$REPO_KERNEL_DIR/halal-kernel-config.fragment'"
run_cmd make -C "$KERNEL_SRC" -j"$(nproc)" bindeb-pkg LOCALVERSION=-halal
echo "Done ($MODE)."
