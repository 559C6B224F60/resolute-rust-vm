#!/bin/sh
set -eu
fail() { printf '%s\n' "$*" >&2; exit 2; }
mode=$1
DIR=$2
shift 2
UX="$DIR/Resolute-Rust-VM-Handoff/15-生产级可用性-x86_64"
if [ "$#" -ne 0 ]; then
    [ "$#" -eq 2 ] && [ "$1" = --run ] || fail 'Usage: launcher [--run "command"]'
    VM_RUN=$2
    export VM_RUN
fi
case "$mode" in
    ubuntu)
        image=resolute-rust.qcow2
        lite_ram=32
        default_net=nat
        default_dist="$DIR/Resolute-Rust-VM-Handoff/resolute-ubuntu-x86_64"
        [ -d "$default_dist" ] || default_dist="$DIR/Resolute-Rust-VM-Handoff/resolute-v10-x86_64"
        ;;
    pure-rust)
        image=resolute-pure-rust.qcow2
        lite_ram=16
        default_net=off
        default_dist="$DIR/Resolute-Rust-VM-Handoff/resolute-pure-rust-x86_64"
        ;;
esac
DIST="${RESOLUTE_DIST:-$default_dist}"
QEMU="${QEMU_SYSTEM_X86_64:-/opt/homebrew/bin/qemu-system-x86_64}"
command -v "$QEMU" >/dev/null 2>&1 || QEMU="qemu-system-x86_64"

case "${VM_PROFILE:-lite}" in
    lite) default_ram=$lite_ram; default_smp=1 ;;
    dev) default_ram=256; default_smp=2 ;;
    heavy) default_ram=512; default_smp=4 ;;
    *) printf '%s\n' 'VM_PROFILE must be lite, dev, or heavy.' >&2; exit 2 ;;
esac
VM_RAM="${VM_RAM:-$default_ram}"
VM_SMP="${VM_SMP:-$default_smp}"
if [ -n "${VM_PORT:-}${VM_FWD:-}${VM_SHARE:-}" ]; then default_net=nat; fi
VM_NET="${VM_NET:-$default_net}"
[ -z "${VM_SHARE:-}" ] || [ "$VM_NET" = nat ] || fail 'VM_SHARE requires NAT.'
[ -z "${VM_PORT:-}" ] || [ "$VM_NET" = nat ] || fail 'VM_PORT requires NAT.'
if [ -n "${VM_PORT:-}" ]; then
    hp=${VM_PORT%%:*}
    gp=${VM_PORT#*:}
    for port in "$hp" "$gp"; do
        case "$port" in ''|*[!0-9]*|0*) fail 'VM_PORT must be HOST:GUEST (1–65535).' ;; esac
        [ "${#port}" -le 5 ] && [ "$port" -le 65535 ] || fail 'VM_PORT must be HOST:GUEST (1–65535).'
    done
    [ "$hp:$gp" = "$VM_PORT" ] || fail 'VM_PORT must be HOST:GUEST (1–65535).'
fi
case "${VM_INIT_DATA_DISK:-0}" in 0|1) ;; *) fail 'VM_INIT_DATA_DISK must be 0 or 1.' ;; esac
control=
if [ "${VM_RUN+x}" = x ] || [ -n "${VM_SHARE:-}" ] || [ "${VM_INIT_DATA_DISK:-0}" = 1 ]; then
    control=1
    [ -z "${VM_BOOT:-}" ] || [ "$VM_BOOT" = direct ] || fail 'VM_SHARE, VM_RUN and VM_INIT_DATA_DISK require direct boot.'
    VM_BOOT=direct
fi
if [ -z "${VM_BOOT:-}" ]; then
    if [ "$VM_NET" = nat ]; then VM_BOOT=direct; else VM_BOOT=rust-bios; fi
fi
VM_ACCEL="${VM_ACCEL:-tcg}"

esc() { printf '%s' "$1" | sed 's/,/,,/g'; }

DISK_OPT="if=none,id=root,format=qcow2,file=$(esc "$DIST/$image")"

set -- \
    -machine q35 -global apic.vapic=off -accel "$VM_ACCEL" -cpu max -smp "$VM_SMP" -m "$VM_RAM" \
    -nodefaults -no-user-config -display none -vga none \
    -no-reboot -rtc base=utc -monitor none -chardev stdio,id=guest,signal=off -serial chardev:guest

case "$VM_NET" in
    nat)
        net=user,id=net0
        if [ -n "${VM_FWD:-}" ]; then net="$net,hostfwd=$VM_FWD"; fi
        if [ -n "${VM_PORT:-}" ]; then net="$net,hostfwd=tcp:127.0.0.1:$hp-:$gp"; fi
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
if [ "${VM_RUN+x}" != x ] && [ -t 1 ]; then printf '%s\n' 'Type exit in the guest to sync the disk and power off.' >&2; fi

if [ -n "$control" ]; then
    command -v python3 >/dev/null 2>&1 || fail 'Python 3 is required for launcher controls.'
    exec python3 "$UX/host_control.py" "$QEMU" "$@"
fi

set +e
"$QEMU" "$@"
rc=$?
[ "$rc" -eq 33 ] && exit 0
exit "$rc"
