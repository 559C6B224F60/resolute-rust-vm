#!/bin/sh
set -eu
DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
variant=${RESOLUTE_ARM64_IMAGE:-pure}
profile=${VM_PROFILE:-lite}
if [ "${1:-}" = --run ]; then
    if [ "$#" -lt 2 ]; then
        printf '%s\n' 'Usage: start-macos-arm64.sh --run "command"' >&2
        exit 2
    fi
    VM_RUN=$2
    shift 2
fi
export VM_RUN


case "$variant:$profile" in
    pure:lite) default_ram=8; default_smp=1 ;;
    pure:dev|pure:heavy) default_ram=16; default_smp=1 ;;
    ubuntu:lite) default_ram=64; default_smp=1 ;;
    ubuntu:dev) default_ram=256; default_smp=1 ;;
    ubuntu:heavy) default_ram=512; default_smp=1 ;;
    *) printf '%s\n' "VM_PROFILE must be lite, dev, or heavy." >&2; exit 2 ;;
esac

case "$variant" in
    pure)
        dist=${RESOLUTE_DIST:-"$DIR/Resolute-Rust-VM-Handoff/resolute-pure-rust-arm64"}
        if [ ! -d "$dist" ] && [ -z "${RESOLUTE_DIST:-}" ]; then
            dist="$DIR/Resolute-Rust-VM-Handoff/resolute-v10-arm64"
        fi
        disk="$dist/rootfs.ext2"
        disk_format=raw
        machine=virt-10.0,secure=off,virtualization=off,gic-version=2
        emulated_cpu=cortex-a53
        ;;
    ubuntu)
        dist=${RESOLUTE_DIST:-"$DIR/Resolute-Rust-VM-Handoff/resolute-ubuntu-arm64"}
        disk="$dist/resolute-ubuntu-arm64.qcow2"
        disk_format=qcow2
        machine=virt-10.0,gic-version=3
        emulated_cpu=cortex-a72
        ;;
esac

if [ ! -f "$disk" ]; then
    printf 'Guest disk missing: %s\n' "$disk" >&2
    exit 2
fi
if [ "$variant" = pure ] && [ -n "${VM_DATA_DISK:-}" ]; then
    printf '%s\n' 'VM_DATA_DISK is supported by the Ubuntu ARM64 image.' >&2
    exit 2
fi

qemu=${QEMU_SYSTEM_AARCH64:-qemu-system-aarch64}
if [ -z "${QEMU_SYSTEM_AARCH64:-}" ] && [ -x /opt/homebrew/bin/qemu-system-aarch64 ]; then
    qemu=/opt/homebrew/bin/qemu-system-aarch64
fi
if ! command -v "$qemu" >/dev/null 2>&1; then
    printf '%s\n' 'Install QEMU with qemu-system-aarch64 and the virt-10.0 machine.' >&2
    exit 127
fi

ram=${VM_RAM:-$default_ram}
smp=${VM_SMP:-$default_smp}
case "$smp" in
    ''|0|*[!0-9]*) printf '%s\n' 'VM_SMP must be a positive integer.' >&2; exit 2 ;;
esac
if [ "$smp" != 1 ]; then
    case "$variant" in
        pure) printf '%s\n' 'ARM64 microkernel: using 1 vCPU.' >&2 ;;
        ubuntu) printf '%s\n' 'Asterinas ARM64 supports one vCPU. Continuing with 1 vCPU.' >&2 ;;
    esac
    smp=1
fi
escape_path() { printf '%s' "$1" | sed 's/,/,,/g'; }
if [ "$variant" = pure ]; then
    set -- -bios "$dist/resolute-arm64-v02.rom" -serial chardev:guest "$@"
else
    init='loglevel=3 console=hvc0 root=/dev/vda rootfstype=ext2 rw init=/usr/local/sbin/vm-init'
    if [ -n "${VM_DATA_DISK:-}" ] && [ "${VM_INIT_DATA_DISK:-0}" = 1 ]; then
        init="$init VM_INIT_DATA_DISK=1"
    fi
    set -- -kernel "$dist/resolute-arm64-kernel" -append "$init" \
        -serial none -device virtio-serial-device \
        -device virtconsole,chardev=guest "$@"
fi

if [ -n "${VM_DATA_DISK:-}" ]; then
    if [ ! -f "$VM_DATA_DISK" ]; then
        printf 'Data disk missing: %s\n' "$VM_DATA_DISK" >&2
        exit 2
    fi
    case "$VM_DATA_DISK" in *.qcow2) data_format=qcow2 ;; *) data_format=raw ;; esac
    set -- "$@" -drive "if=none,id=data,format=$data_format,file=$(escape_path "$VM_DATA_DISK")" \
        -device virtio-blk-device,drive=data
fi
case "${VM_NET:-nat}" in
    nat)
        netdev=user,id=net0
        if [ -n "${VM_PORT:-}" ]; then
            host_port=${VM_PORT%%:*}
            guest_port=${VM_PORT#*:}
            case "$host_port:$guest_port" in
                :*|*:|*:*:*|*[!0-9:]*) printf '%s\n' 'VM_PORT must be HOST:GUEST.' >&2; exit 2 ;;
            esac
            if [ "$host_port" = "$VM_PORT" ] ||
                ! [ "$host_port" -ge 1 ] || ! [ "$host_port" -le 65535 ] ||
                ! [ "$guest_port" -ge 1 ] || ! [ "$guest_port" -le 65535 ]; then
                printf '%s\n' 'VM_PORT must contain two ports from 1 to 65535.' >&2
                exit 2
            fi
            netdev="$netdev,hostfwd=tcp:127.0.0.1:$host_port-:$guest_port"
        fi
        if [ -n "${VM_FWD:-}" ]; then netdev="$netdev,hostfwd=$VM_FWD"; fi
        set -- "$@" -netdev "$netdev" -device virtio-net-device,netdev=net0
        ;;
    off)
        if [ -n "${VM_SHARE:-}${VM_PORT:-}${VM_FWD:-}" ]; then
            printf '%s\n' 'VM_SHARE, VM_PORT and VM_FWD require VM_NET=nat.' >&2
            exit 2
        fi
        set -- "$@" -nic none
        ;;
    *) printf '%s\n' 'VM_NET must be nat or off.' >&2; exit 2 ;;
esac
set -- -machine "$machine" \
    -m "${ram}M" -smp "$smp" -nodefaults -no-user-config -display none -monitor none -no-reboot \
    -global virtio-mmio.force-legacy=false \
    -rtc base=utc -device virtio-rng-device \
    -drive "if=none,id=root,format=$disk_format,cache=writeback,file=$(escape_path "$disk")" \
    -device virtio-blk-device,drive=root "$@"

probe_hvf() (
    probe_dir=$(mktemp -d "${TMPDIR:-/tmp}/resolute-hvf.XXXXXXXX") || exit 1
    probe_pid=
    cleanup() {
        if [ -n "$probe_pid" ]; then
            kill -KILL "$probe_pid" 2>/dev/null || :
            wait "$probe_pid" 2>/dev/null || :
        fi
        rm -rf -- "$probe_dir"
    }
    trap cleanup 0
    trap 'exit 1' HUP INT TERM
    TMPDIR="$probe_dir" "$qemu" -accel hvf -cpu "${VM_CPU:-host}" \
        -snapshot -chardev "file,id=guest,path=$(escape_path "$probe_dir/serial")" \
        "$@" </dev/null >/dev/null 2>&1 &
    probe_pid=$!
    # Wait about three seconds at most for the guest's interactive shell.
    polls=0
    while [ "$polls" -lt 60 ]; do
        if grep -qF 'resolute# ' "$probe_dir/serial" 2>/dev/null; then
            kill -0 "$probe_pid" 2>/dev/null
            exit $?
        fi
        if ! kill -0 "$probe_pid" 2>/dev/null; then
            exit 1
        fi
        sleep 0.05
        polls=$((polls + 1))
    done
    exit 1
)

accel=${VM_ACCEL:-auto}
if [ "$accel" = auto ]; then
    accel=tcg
    if [ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ]; then
        if probe_hvf "$@"; then
            accel=hvf
        else
            printf '%s\n' 'HVF did not reach the guest shell. Starting with QEMU TCG.' >&2
        fi
    fi
fi
case "$accel" in
    hvf|kvm) default_cpu=host ;;
    tcg) default_cpu=$emulated_cpu ;;
    *) printf '%s\n' 'VM_ACCEL must be auto, hvf, kvm, or tcg.' >&2; exit 2 ;;
esac
if [ "${VM_SNAPSHOT:-0}" = 1 ]; then set -- "$@" -snapshot; fi
if [ -n "${VM_RUN:-}${VM_SHARE:-}" ]; then
    exec python3 -B "$DIR/Resolute-Rust-VM-Handoff/15-生产级可用性-arm64/run_guest.py" \
        "$qemu" -accel "$accel" -cpu "${VM_CPU:-$default_cpu}" -chardev stdio,id=guest,signal=off "$@"
fi
if [ -t 1 ]; then printf '%s\n' 'Type exit in the guest to sync the disk and power off.' >&2; fi

exec "$qemu" -accel "$accel" -cpu "${VM_CPU:-$default_cpu}" \
    -chardev stdio,id=guest,signal=off "$@"
