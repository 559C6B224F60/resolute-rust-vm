#!/bin/sh
# Launch Resolute Rust VM v1.0 (100% Pure-Rust Zero-Libc x86-64 Micro-Image) on macOS native QEMU.
set -eu
DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
DIST="${RESOLUTE_DIST:-$DIR/Resolute-Rust-VM-Handoff/resolute-pure-rust-x86_64}"
QEMU="${QEMU_SYSTEM_X86_64:-/opt/homebrew/bin/qemu-system-x86_64}"
command -v "$QEMU" >/dev/null 2>&1 || QEMU="qemu-system-x86_64"

VM_NET="${VM_NET:-off}"           # off | nat
if [ -z "${VM_BOOT:-}" ]; then
    if [ "$VM_NET" = "nat" ]; then VM_BOOT=direct; else VM_BOOT=rust-bios; fi
fi
VM_RAM="${VM_RAM:-16}"            # 16 | 24 | 32
VM_SNAPSHOT="${VM_SNAPSHOT:-0}"   # 0 | 1
VM_ACCEL="${VM_ACCEL:-tcg}"

esc() { printf '%s' "$1" | sed 's/,/,,/g'; }

DISK_OPT="if=none,id=root,format=qcow2,file=$(esc "$DIST/resolute-pure-rust.qcow2")"
[ "$VM_SNAPSHOT" = "1" ] && DISK_OPT="$DISK_OPT,snapshot=on"

set -- \
    -machine q35 -global apic.vapic=off -accel "$VM_ACCEL" -cpu max -smp 1 -m "$VM_RAM" \
    -nodefaults -no-user-config -display none -vga none \
    -no-reboot -monitor none -serial stdio

if [ "$VM_NET" = "nat" ]; then
    set -- "$@" -netdev user,id=net0 -device virtio-net-pci,netdev=net0,disable-legacy=on
else
    set -- "$@" -nic none
fi

case "$VM_BOOT" in
    rust-bios)
        set -- "$@" -bios "$DIST/bios.bin" -fw_cfg "name=opt/resolute/kernel,file=$(esc "$DIST/resolute-kernel")"
        ;;
    direct)
        set -- "$@" -kernel "$DIST/resolute-kernel" \
            -append 'earlycon loglevel=3 console=ttyS0 root=/dev/vda2 rootfstype=ext2 rw init=/usr/local/sbin/vm-init'
        ;;
    uefi)
        set -- "$@" \
            -drive "if=pflash,format=raw,readonly=on,file=$(esc "$DIST/firmware/OVMF_CODE_4M.fd")" \
            -drive "if=pflash,format=raw,snapshot=on,file=$(esc "$DIST/firmware/OVMF_VARS_4M.fd")"
        ;;
    *)
        echo "Unsupported VM_BOOT=$VM_BOOT (use rust-bios, direct, or uefi)" >&2
        exit 2
        ;;
esac

set -- "$@" \
    -device isa-debug-exit,iobase=0xf4,iosize=4 \
    -drive "$DISK_OPT" \
    -device virtio-blk-pci,drive=root,disable-legacy=on,queue-size=64,num-queues=1,discard=off,write-zeroes=off,event_idx=off,indirect_desc=off,queue_reset=off \
    -device virtio-rng-pci,disable-legacy=on \
    -device virtio-serial-pci,disable-legacy=on \
    -chardev null,id=quiet -device virtconsole,chardev=quiet

set +e
"$QEMU" "$@"
rc=$?
[ "$rc" -eq 33 ] && exit 0
exit "$rc"
