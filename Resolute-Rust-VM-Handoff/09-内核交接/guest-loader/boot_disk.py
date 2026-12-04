"""Boot the v0.7 migration disk through the Rust loader on QEMU q35."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess

from verify_loader import KERNEL_SHA256


def board(rom, disk, kernel, memory, snapshot):
    root = f"if=none,id=root,format=qcow2,file={escape(disk)}"
    if snapshot:
        root += ",snapshot=on"
    return [
        os.environ.get("QEMU", "qemu-system-x86_64"), "-machine", "q35",
        "-global", "apic.vapic=off", "-accel", "tcg", "-cpu", "max", "-smp", "1", "-m", str(memory),
        "-nodefaults", "-no-user-config", "-display", "none", "-vga", "none", "-nic", "none",
        "-no-reboot", "-monitor", "none", "-serial", "stdio", "-bios", str(rom),
        "-fw_cfg", f"name=opt/resolute/kernel,file={escape(kernel)}",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=4",
        "-drive", root,
        "-device", "virtio-blk-pci,drive=root,disable-legacy=on,queue-size=64,num-queues=1,discard=off,"
                   "write-zeroes=off,event_idx=off,indirect_desc=off,queue_reset=off",
        "-device", "virtio-rng-pci,disable-legacy=on",
        "-device", "virtio-serial-pci,disable-legacy=on",
        "-chardev", "null,id=quiet", "-device", "virtconsole,chardev=quiet",
    ]


def escape(path):
    return str(path.resolve()).replace(",", ",,")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rom", required=True, type=Path)
    parser.add_argument("--disk", required=True, type=Path)
    parser.add_argument("--kernel", required=True, type=Path)
    parser.add_argument("--memory", default=48, choices=(32, 40, 48, 64, 96), type=int)
    parser.add_argument("--write-disk", action="store_true", help="persist changes to the supplied disk")
    args = parser.parse_args()
    if hashlib.sha256(args.kernel.read_bytes()).hexdigest() != KERNEL_SHA256:
        parser.error("unexpected v0.7 kernel input")
    code = subprocess.call(board(args.rom, args.disk, args.kernel, args.memory, not args.write_disk))
    return 0 if code == 33 else code


if __name__ == "__main__":
    raise SystemExit(main())
