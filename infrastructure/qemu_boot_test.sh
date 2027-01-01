#!/bin/bash
# ☪ Halal OS - Headless ISO boot test
# Boots the ISO from its own GRUB menu and passes only when the system reaches a login
# prompt on the serial console. Fails on a kernel panic, a live-boot failure, an early
# QEMU exit, or a timeout.
#
# Usage: qemu_boot_test.sh <iso> [log-file]     BOOT_TIMEOUT=<seconds> (default 600)

set -euo pipefail

ISO="${1:?usage: qemu_boot_test.sh <iso> [log-file]}"
LOG="${2:-qemu-boot.log}"
BOOT_TIMEOUT="${BOOT_TIMEOUT:-600}"

READY=' login: *$'
BROKEN='Kernel panic|\(initramfs\)|Unable to find a medium|emergency mode|rescue mode'

[ -f "$ISO" ] || { echo "❌ ISO not found: $ISO" >&2; exit 1; }
: > "$LOG"

ACCEL=()
if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
    ACCEL=(-enable-kvm -cpu host)
fi

qemu-system-x86_64 "${ACCEL[@]}" -m 4096 -smp 2 -boot d -cdrom "$ISO" \
    -display none -monitor none -serial "file:$LOG" -no-reboot &
QEMU_PID=$!
trap 'kill "$QEMU_PID" 2>/dev/null || true' EXIT

fail() {
    echo "❌ $1 after ${SECONDS}s. Last serial output:" >&2
    tail -n 60 "$LOG" >&2
    exit 1
}

# Drop carriage returns and terminal escapes before matching
seen() { tr -d '\r' < "$LOG" | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' | grep -aqE "$1"; }

SECONDS=0
while (( SECONDS < BOOT_TIMEOUT )); do
    if seen "$BROKEN"; then fail "Boot failed"; fi
    if seen "$READY"; then
        echo "✅ $(basename "$ISO") reached a login prompt in ${SECONDS}s"
        exit 0
    fi
    kill -0 "$QEMU_PID" 2>/dev/null || fail "QEMU exited before the system booted"
    sleep 2
done
fail "No login prompt"
