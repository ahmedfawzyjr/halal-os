#!/bin/bash
# Halal OS Phase 1 Filesystem Provisioner: LUKS2 (Argon2id) + Btrfs Subvolumes
# Safe by default: runs in --dry-run mode unless --apply --device /dev/sdX is explicitly passed.

set -euo pipefail

MODE="dry-run"
DEVICE=""
MAPPER_NAME="halal_crypt"
MOUNT_ROOT="/mnt/halal-target"
BTRFS_OPTS="compress=zstd:3,noatime,space_cache=v2,ssd"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --apply) MODE="apply"; shift ;;
    --dry-run) MODE="dry-run"; shift ;;
    --device) DEVICE="$2"; shift 2 ;;
    --mapper) MAPPER_NAME="$2"; shift 2 ;;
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

if [[ -z "$DEVICE" ]]; then
  echo "Usage: $0 --device /dev/nvme0n1p2 [--dry-run | --apply] [--mapper halal_crypt]"
  exit 1
fi

echo "=== Halal OS LUKS2 + Btrfs Provisioning ($MODE) ==="
run_cmd cryptsetup luksFormat --type luks2 --cipher aes-xts-plain64 --key-size 512 --pbkdf argon2id "$DEVICE"
run_cmd cryptsetup open "$DEVICE" "$MAPPER_NAME"
run_cmd mkfs.btrfs -f -L "HALAL_OS_ROOT" "/dev/mapper/$MAPPER_NAME"

run_cmd mkdir -p "$MOUNT_ROOT"
run_cmd mount "/dev/mapper/$MAPPER_NAME" "$MOUNT_ROOT"
for subvol in @ @home @snapshots @var_log; do
  run_cmd btrfs subvolume create "$MOUNT_ROOT/$subvol"
done
run_cmd umount "$MOUNT_ROOT"

# Mount primary subvolumes with Zstd level-3 compression
run_cmd mount -o "subvol=@,$BTRFS_OPTS" "/dev/mapper/$MAPPER_NAME" "$MOUNT_ROOT"
run_cmd mkdir -p "$MOUNT_ROOT/home" "$MOUNT_ROOT/.snapshots" "$MOUNT_ROOT/var/log"
run_cmd mount -o "subvol=@home,$BTRFS_OPTS" "/dev/mapper/$MAPPER_NAME" "$MOUNT_ROOT/home"
run_cmd mount -o "subvol=@snapshots,$BTRFS_OPTS" "/dev/mapper/$MAPPER_NAME" "$MOUNT_ROOT/.snapshots"
run_cmd mount -o "subvol=@var_log,$BTRFS_OPTS" "/dev/mapper/$MAPPER_NAME" "$MOUNT_ROOT/var/log"

echo "Snapper retention policy: TIMELINE_LIMIT_HOURLY=12, DAILY=7, WEEKLY=4, MONTHLY=3"
echo "Done ($MODE)."
