#!/bin/sh
# Launch the x86-64 Ubuntu 26.04 compatibility image with QEMU.
set -eu
DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
DIST_ROOT="$DIR/Resolute-Rust-VM-Handoff"
DEFAULT_DIST="$DIST_ROOT/resolute-ubuntu-x86_64"
[ -d "$DEFAULT_DIST" ] || DEFAULT_DIST="$DIST_ROOT/resolute-v10-x86_64"
DIST="${RESOLUTE_DIST:-$DEFAULT_DIST}"
QEMU="${QEMU_SYSTEM_X86_64:-/opt/homebrew/bin/qemu-system-x86_64}"
command -v "$QEMU" >/dev/null 2>&1 || QEMU="qemu-system-x86_64"

case "${VM_PROFILE:-lite}" in
    lite) default_ram=32; default_smp=1 ;;
    dev) default_ram=256; default_smp=2 ;;
    heavy) default_ram=512; default_smp=4 ;;
    *) printf '%s\n' 'VM_PROFILE must be lite, dev, or heavy.' >&2; exit 2 ;;
esac
VM_RAM="${VM_RAM:-$default_ram}"
VM_SMP="${VM_SMP:-$default_smp}"
VM_NET="${VM_NET:-nat}"
if [ -z "${VM_BOOT:-}" ]; then
    if [ "$VM_NET" = nat ]; then VM_BOOT=direct; else VM_BOOT=rust-bios; fi
fi
VM_ACCEL="${VM_ACCEL:-tcg}"

esc() { printf '%s' "$1" | sed 's/,/,,/g'; }

DISK_OPT="if=none,id=root,format=qcow2,file=$(esc "$DIST/resolute-rust.qcow2")"

set -- \
    -machine q35 -global apic.vapic=off -accel "$VM_ACCEL" -cpu max -smp "$VM_SMP" -m "$VM_RAM" \
    -nodefaults -no-user-config -display none -vga none \
    -no-reboot -monitor none -chardev stdio,id=guest,signal=off -serial chardev:guest

case "$VM_NET" in
    nat)
        net=user,id=net0
        if [ -n "${VM_FWD:-}" ]; then net="$net,hostfwd=$VM_FWD"; fi
        set -- "$@" -netdev "$net" -device virtio-net-pci,netdev=net0,disable-legacy=on
        ;;
    off) set -- "$@" -nic none ;;
    *) printf '%s\n' 'VM_NET must be nat or off.' >&2; exit 2 ;;
esac

case "$VM_BOOT" in
    rust-bios)
        set -- "$@" -bios "$DIST/bios.bin" -fw_cfg "name=opt/resolute/kernel,file=$(esc "$DIST/resolute-kernel")"
        ;;
    uefi)
        set -- "$@" \
            -drive "if=pflash,format=raw,readonly=on,file=$(esc "$DIST/firmware/OVMF_CODE_4M.fd")" \
            -drive "if=pflash,format=raw,snapshot=on,file=$(esc "$DIST/firmware/OVMF_VARS_4M.fd")"
        ;;
    direct)
        set -- "$@" -kernel "$DIST/resolute-kernel" \
            -append 'earlycon loglevel=3 console=ttyS0 root=/dev/vda2 rootfstype=ext2 rw init=/usr/local/sbin/vm-init'
        ;;
    *)
        echo "Unsupported VM_BOOT=$VM_BOOT (use rust-bios, uefi, or direct)" >&2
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

if [ -n "${VM_DATA_DISK:-}" ]; then
    if [ ! -f "$VM_DATA_DISK" ]; then
        printf 'Data disk missing: %s\n' "$VM_DATA_DISK" >&2
        exit 2
    fi
    case "$VM_DATA_DISK" in *.qcow2) data_format=qcow2 ;; *) data_format=raw ;; esac
    set -- "$@" \
        -drive "if=none,id=data,format=$data_format,file=$(esc "$VM_DATA_DISK")" \
        -device virtio-blk-pci,drive=data,disable-legacy=on,queue-size=64,num-queues=1,discard=off,write-zeroes=off,event_idx=off,indirect_desc=off,queue_reset=off
fi
if [ "${VM_SNAPSHOT:-0}" = 1 ]; then set -- "$@" -snapshot; fi
if [ -t 1 ]; then printf '%s\n' 'Type exit in the guest to sync the disk and power off.' >&2; fi

set +e
"$QEMU" "$@"
rc=$?
[ "$rc" -eq 33 ] && exit 0
exit "$rc"
