"""Verify the real v0.7 flat image and optionally test the Rust boot planner."""
import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
import tempfile
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
IMAGE_SHA = "38093924093b7dd9ca65bd98c4e13bfa5028188c3fbdf3f0c80cccb65b381e62"
INFO_BASE = 0x18000
MIB = 1 << 20
BIOS_END = 0x70000
CMDLINE = b"earlycon loglevel=3 console=ttyS0 root=/dev/vda2 rootfstype=ext2 rw init=/usr/local/sbin/vm-init"


def check(actual, expected, name):
    if actual != expected:
        raise ValueError(f"{name}: got {actual!r}, expected {expected!r}")


def file_entry(name, length, selector):
    return struct.pack(">IHH56s", length, selector, 0, name)


def directory(kernel_size, e820_size, e820_selector=0x2F):
    entries = (
        file_entry(b"etc/e820", e820_size, e820_selector),
        file_entry(b"etc/other", 13, 0x20),
        file_entry(b"opt/resolute/kernel", kernel_size, 0x3A),
    )
    return struct.pack(">I", len(entries)) + b"".join(entries)


def area(start, stop, kind):
    return struct.pack("<QQI", start, stop - start, kind)


def read_info(raw, ram):
    check(len(raw), 4096, "boot information page")
    flags, lower, upper, _, command = struct.unpack_from("<5I", raw)
    check((flags, lower, upper), (0x245, 448, (ram - MIB) // 1024), "Multiboot flags and RAM sizes")
    size, address = struct.unpack_from("<II", raw, 44)
    loader, = struct.unpack_from("<I", raw, 64)
    check(address, INFO_BASE + 120, "memory map address")
    check(size, 5 * 24, "memory map length")
    expected = [
        (20, 0, INFO_BASE, 1),
        (20, INFO_BASE, 4096, 2),
        (20, INFO_BASE + 4096, BIOS_END - INFO_BASE - 4096, 1),
        (20, BIOS_END, MIB - BIOS_END, 2),
        (20, MIB, ram - MIB, 1),
    ]
    check(list(struct.iter_unpack("<IQQI", raw[120:120 + size])), expected, "bounded memory map")
    command_offset = 120 + size
    loader_offset = command_offset + len(CMDLINE) + 1
    check(command, INFO_BASE + command_offset, "command line pointer")
    check(loader, INFO_BASE + loader_offset, "loader name pointer")
    check(raw[command_offset:loader_offset], CMDLINE + b"\0", "kernel command line")
    label = b"Resolute Rust VM\0"
    check(raw[loader_offset:loader_offset + len(label)], label, "loader name and terminator")
    check(raw[88:116], bytes(28), "framebuffer is absent")
    check(raw[loader_offset + len(label):], bytes(len(raw) - loader_offset - len(label)), "zero-filled tail")


def run_planner(planner, work, image):
    kernel = work / "kernel"
    file_list = work / "directory"
    e820 = work / "e820"
    info = work / "info"
    kernel.write_bytes(image)
    args = [planner, kernel, file_list, e820, info]
    for ram in (32 * MIB, 96 * MIB):
        layout = area(0, ram, 1)
        e820.write_bytes(layout)
        file_list.write_bytes(directory(len(image), len(layout)))
        result = subprocess.run(args, check=True, capture_output=True, timeout=5)
        if b"entry=0x1001248 eax=0x2badb002 ebx=0x18000" not in result.stdout:
            raise ValueError(f"unexpected kernel handoff: {result.stdout!r}")
        expected_dma = struct.pack(">IIQ", 0x003A000A, len(image), 0x1000000).hex().encode()
        if b"fw_cfg_dma=" + expected_dma not in result.stdout.splitlines():
            raise ValueError(f"unexpected kernel DMA descriptor: {result.stdout!r}")
        read_info(info.read_bytes(), ram)

    valid = area(0, 32 * MIB, 1)
    overlap = valid + area(0x1500000, 0x1600000, 2)
    bad_entry = bytearray(image)
    struct.pack_into("<I", bad_entry, 28, 0x1570000)
    bad_checksum = bytearray(image)
    bad_checksum[8] ^= 1
    for label, contents, memory, index in (
        ("kernel below required RAM", image, area(0, 20 * MIB, 1), 0x2F),
        ("overlapping E820", image, overlap, 0x2F),
        ("duplicate fw_cfg selector", image, valid, 0x3A),
        ("entry in BSS", bad_entry, valid, 0x2F),
        ("invalid Multiboot checksum", bad_checksum, valid, 0x2F),
    ):
        kernel.write_bytes(contents)
        e820.write_bytes(memory)
        file_list.write_bytes(directory(len(contents), len(memory), index))
        info.write_bytes(b"previous")
        result = subprocess.run(args, check=False, capture_output=True, timeout=5)
        check(result.returncode, 1, label)
        check(info.read_bytes(), b"previous", f"{label} preserves output on error")
    print("Rust planner: two memory sizes and five invalid inputs checked with fixture fw_cfg data")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--planner", type=Path)
    args = parser.parse_args()
    with ZipFile(HERE.parent / "Resolute-Rust-VM-0.7.zip") as archive:
        image = archive.read("resolute-kernel")
    check(hashlib.sha256(image).hexdigest(), IMAGE_SHA, "published flat kernel digest")
    magic, flags, checksum, header, start, end, bss_end, entry = struct.unpack_from("<8I", image)
    check((magic, flags, (magic + flags + checksum) & 0xFFFFFFFF), (0x1BADB002, 0x10003, 0), "flat Multiboot header")
    check((header, start, end, bss_end, entry),
          (0x1000000, 0x1000000, 0x156D914, 0x1574800, 0x1001248), "published image boundaries")
    check(len(image), end - start, "load size")
    check(entry - start, 0x1248, "entry offset")
    print(f"v0.7 flat image verified: {len(image)} image bytes, {bss_end-end} BSS bytes, entry {entry:#x}")
    if args.planner:
        with tempfile.TemporaryDirectory(prefix="resolute-kernel-handoff-") as place:
            run_planner(args.planner.resolve(), Path(place), image)
    else:
        print("Reference artifact only. Rust planner and guest entry were not executed.")


if __name__ == "__main__":
    main()
