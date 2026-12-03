#!/bin/sh
# Launch Resolute Rust VM v1.0 (Native ARM64 EL1->EL0 Pure-Rust + Writable ext2) on macOS native QEMU.
set -eu
DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
DIST="${RESOLUTE_DIST:-$DIR/Resolute-Rust-VM-Handoff/resolute-v10-arm64}"
QEMU="${QEMU_SYSTEM_AARCH64:-/opt/homebrew/bin/qemu-system-aarch64}"
command -v "$QEMU" >/dev/null 2>&1 || QEMU="qemu-system-aarch64"

VM_RAM="${VM_RAM:-8}"             # 8 | 16 | 32
VM_SNAPSHOT="${VM_SNAPSHOT:-0}"   # 0 | 1
VM_ACCEL="${VM_ACCEL:-tcg}"
VM_CPU="${VM_CPU:-cortex-a53}"

esc() { printf '%s' "$1" | sed 's/,/,,/g'; }

DISK_OPT="if=none,id=root,format=raw,cache=writeback,file=$(esc "$DIST/rootfs.ext2")"
[ "$VM_SNAPSHOT" = "1" ] && DISK_OPT="$DISK_OPT,snapshot=on"

exec "$QEMU" \
    -machine virt-10.0,secure=off,virtualization=off,gic-version=2 \
    -accel "$VM_ACCEL" -cpu "$VM_CPU" -m "${VM_RAM}M" -smp 1 \
    -nodefaults -no-user-config -display none -nic none -no-reboot -monitor none \
    -bios "$DIST/resolute-arm64-v02.rom" \
    -global virtio-mmio.force-legacy=false \
    -drive "$DISK_OPT" \
    -device virtio-blk-device,drive=root \
    -serial stdio \
    "$@"
