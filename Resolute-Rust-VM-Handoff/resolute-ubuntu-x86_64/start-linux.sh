#!/bin/sh
set -eu
cd "$(dirname "$0")"
qemu=${QEMU_BIN:-qemu-system-x86_64}
command -v "$qemu" >/dev/null || { echo "Install qemu-system-x86, then run this script again."; exit 1; }
[ "$#" -le 1 ] || { echo "Usage: sh start-linux.sh [low|fast]"; exit 2; }
cores=1
case "${1:-}" in
    "") default_ram=96 ;;
    low) default_ram=48 ;;
    fast) default_ram=256; cores=2 ;;
    *) echo "Usage: sh start-linux.sh [low|fast]"; exit 2 ;;
esac
ram=${VM_RAM:-$default_ram}
case "$ram" in ''|*[!0-9]*) echo "VM_RAM must be a whole number of MiB."; exit 2;; esac
case "$ram" in *[1-9]*) ;; *) echo "VM_RAM must be greater than zero."; exit 2 ;; esac
accel=tcg
cpu=max
if [ "${VM_ACCEL:-auto}" != tcg ] && [ -r /dev/kvm ] && [ -w /dev/kvm ]; then accel=kvm; cpu=host; fi
case "${VM_NET:-nat}" in
    off) set -- ;;
    nat) set -- -netdev user,id=nat -device virtio-net-pci,netdev=nat,disable-legacy=on,csum=off,ctrl_guest_offloads=off,ctrl_mac_addr=off,ctrl_rx_extra=off,ctrl_rx=off,ctrl_vlan=off,ctrl_vq=off,event_idx=off,guest_announce=off,guest_csum=off,guest_ecn=off,guest_tso4=off,guest_tso6=off,guest_ufo=off,guest_uso4=off,guest_uso6=off,host_ecn=off,host_tso4=off,host_tso6=off,host_ufo=off,host_uso=off,indirect_desc=off,mrg_rxbuf=off,queue_reset=off ;;
    *) echo "VM_NET must be off or nat."; exit 2 ;;
esac
boot=${VM_BOOT:-auto}
if [ "$boot" = auto ]; then
    # OVMF needs more RAM to load the application and stage the ELF.
    if [ "$ram" -lt 64 ]; then boot=direct; else boot=uefi; fi
fi
case "$boot" in
    direct|bios)
        set -- "$@" -kernel resolute-kernel -append \
            'earlycon loglevel=3 console=ttyS0 root=/dev/vda2 rootfstype=ext2 rw init=/usr/local/sbin/vm-init'
        ;;
    uefi)
        mkdir -p state
        if [ ! -e state/vars.fd ]; then cp firmware/OVMF_VARS_4M.fd state/vars.fd; fi
        set -- "$@" \
            -drive if=pflash,format=raw,unit=0,readonly=on,file=firmware/OVMF_CODE_4M.fd \
            -drive if=pflash,format=raw,unit=1,file=state/vars.fd
        ;;
    *) echo "VM_BOOT must be auto, direct, bios, or uefi."; exit 2 ;;
esac
rc=0
"$qemu" -machine q35 -smp "$cores" -m "$ram" -accel "$accel" -cpu "$cpu" \
    -nodefaults -no-reboot -display none -device VGA -monitor none -serial stdio \
    -device isa-debug-exit,iobase=0xf4,iosize=4 \
    -drive if=none,id=root,format=qcow2,file=resolute-rust.qcow2 \
    -device virtio-blk-pci,drive=root,disable-legacy=on,queue-size=64,num-queues=1,discard=off,write-zeroes=off,event_idx=off,indirect_desc=off,queue_reset=off \
    -device virtio-rng-pci,disable-legacy=on -device virtio-serial-pci,disable-legacy=on \
    -chardev null,id=quiet -device virtconsole,chardev=quiet "$@" || rc=$?
# Asterinas signals a clean shutdown using the QEMU debug-exit device.
if [ "$rc" = 33 ]; then exit 0; fi
exit "$rc"
