#!/bin/sh
set -eu
DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
variant=${RESOLUTE_ARM64_IMAGE:-pure}
profile=${VM_PROFILE:-lite}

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

accel=${VM_ACCEL:-auto}
if [ "$accel" = auto ]; then
    accel=tcg
    if [ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ]; then
        if printf '%s\n' '{"execute":"qmp_capabilities"}' '{"execute":"quit"}' |
            "$qemu" -machine "$machine" -accel hvf -cpu host -m 64M -smp 1 \
                -nodefaults -no-user-config -display none -monitor none -serial none \
                -S -qmp stdio 2>/dev/null | grep '"return"' >/dev/null; then
            accel=hvf
        else
            printf '%s\n' 'HVF unavailable. Starting with QEMU TCG.' >&2
        fi
    fi
fi
case "$accel" in
    hvf|kvm) default_cpu=host ;;
    tcg) default_cpu=$emulated_cpu ;;
    *) printf '%s\n' 'VM_ACCEL must be auto, hvf, kvm, or tcg.' >&2; exit 2 ;;
esac
ram=${VM_RAM:-$default_ram}
smp=${VM_SMP:-$default_smp}
if [ "$variant" = pure ] && [ "$smp" != 1 ]; then
    printf '%s\n' 'The ARM64 micro kernel runs with one vCPU.' >&2
    exit 2
fi
escape_path() { printf '%s' "$1" | sed 's/,/,,/g'; }
if [ "$variant" = pure ]; then
    set -- -bios "$dist/resolute-arm64-v02.rom" \
        -chardev stdio,id=guest,signal=off -serial chardev:guest "$@"
else
    init='loglevel=3 console=hvc0 root=/dev/vda rootfstype=ext2 rw init=/usr/local/sbin/vm-init'
    set -- -kernel "$dist/resolute-arm64-kernel" -append "$init" \
        -serial none -device virtio-serial-device \
        -chardev stdio,id=guest,signal=off -device virtconsole,chardev=guest \
        -device virtio-rng-device "$@"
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
        if [ -n "${VM_FWD:-}" ]; then netdev="$netdev,hostfwd=$VM_FWD"; fi
        set -- "$@" -netdev "$netdev" -device virtio-net-device,netdev=net0
        ;;
    off) set -- "$@" -nic none ;;
    *) printf '%s\n' 'VM_NET must be nat or off.' >&2; exit 2 ;;
esac
if [ "${VM_SNAPSHOT:-0}" = 1 ]; then set -- "$@" -snapshot; fi
if [ -t 1 ]; then printf '%s\n' 'Type exit in the guest to sync the disk and power off.' >&2; fi

exec "$qemu" -machine "$machine" -accel "$accel" -cpu "${VM_CPU:-$default_cpu}" \
    -m "${ram}M" -smp "$smp" -nodefaults -no-user-config -display none -monitor none -no-reboot \
    -global virtio-mmio.force-legacy=false \
    -drive "if=none,id=root,format=$disk_format,cache=writeback,file=$(escape_path "$disk")" \
    -device virtio-blk-device,drive=root "$@"
