"""Pack the standalone loader ROM and test entry to the frozen v0.7 kernel."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "07-64位长模式/guest"))
from verify import Qmp, dump_ram, require

SLOTS = {
    "firmware": (0x2000, 0x3000),
    "protected": (0x3000, 0x3200),
    "loader": (0x3200, 0xFFF0),
    "reset": (0xFFF0, 0x10000),
}
ALLOCATED = SLOTS.keys() | {"multiboot_info", "loader_scratch"}
KERNEL_SHA256 = "38093924093b7dd9ca65bd98c4e13bfa5028188c3fbdf3f0c80cccb65b381e62"
KERNEL_ENTRY = 0x1001248
BOOT_INFO = 0x18000


def verify_handoff_instructions(disassembly):
    instructions = [
        "".join(line.split())
        for line in re.findall(r"(?m)^\s*[0-9a-f]+:[ \t]+([^\n]+)", disassembly)
    ]
    needed = ("cli", "cld", "mov%ax,%fs", "mov%ax,%gs")
    remaining = iter(instructions)
    for mnemonic in needed:
        require(any(value == mnemonic for value in remaining), f"kernel handoff lost {mnemonic}")
    final = ["mov0x19200,%edx", "mov$0x2badb002,%eax", "mov$0x18000,%ebx", "jmp*%edx"]
    require(instructions[-4:] == final, "kernel handoff lost the Multiboot register values or jump")


def pack(output):
    verify_handoff_instructions((output / "handoff-disassembly.log").read_text())
    sections = re.findall(
        r"(?m)^\s*\d+\s+\.(\S+)\s+([0-9a-f]+)[^\n]*\n([^\n]*\bALLOC\b[^\n]*)",
        (output / "sections.log").read_text(),
    )
    allocated = {name: flags for name, size, flags in sections if int(size, 16)}
    require(allocated.keys() == ALLOCATED, f"unexpected allocatable sections: {allocated.keys()}")
    for section in ("multiboot_info", "loader_scratch"):
        require("CONTENTS" not in allocated[section], f"{section} must be NOLOAD")
    rom = bytearray(b"\xff" * 65536)
    for name, (start, end) in SLOTS.items():
        code = (output / f"{name}.bin").read_bytes()
        require(0 < len(code) <= end - start, f"out-of-bounds ROM section {name}")
        rom[start:start + len(code)] = code
    (output / "bios.bin").write_bytes(rom)


def wait_trace(child, path, address, serial):
    end = time.monotonic() + 5
    pattern = re.compile(rb"(?im)^0x0*" + f"{address:x}".encode() + rb":")
    buffered = b""
    with path.open("rb") as log:
        while time.monotonic() < end and child.poll() is None:
            buffered += log.read(65536)
            if pattern.search(buffered):
                return
            buffered = buffered[-64:]
            if serial.exists() and serial.read_bytes() == b"F":
                raise RuntimeError("Rust firmware reported a load failure")
            time.sleep(0.015)
    raise TimeoutError(f"QEMU trace did not reach {address:#x}")


def verify_acpi(qmp, temp, output, info):
    ebda = dump_ram(qmp, 0x40E, 2, temp / "ebda")
    require(struct.unpack("<H", ebda)[0] == 0x9FC0, "unexpected EBDA segment")
    rsdp = dump_ram(qmp, 0x9FC00, 20, temp / "rsdp")
    require(rsdp[:8] == b"RSD PTR " and rsdp[15] == 0 and sum(rsdp) % 256 == 0, "invalid BIOS RSDP")
    tables = dump_ram(qmp, 0x70000, 0x2FC00, temp / "acpi")
    (output / "acpi-rsdp.bin").write_bytes(rsdp)
    (output / "acpi-tables.bin").write_bytes(tables)
    def table(address):
        offset = address - 0x70000
        require(0 <= offset <= len(tables) - 36, "ACPI header outside reserved memory")
        signature, size = struct.unpack_from("<4sI", tables, offset)
        require(36 <= size <= len(tables) - offset, "ACPI table size outside reserved memory")
        raw = tables[offset:offset + size]
        require(sum(raw) % 256 == 0, f"{signature!r} checksum mismatch")
        return raw
    root_address, = struct.unpack_from("<I", rsdp, 16)
    root = table(root_address)
    require(root[:4] == b"RSDT" and (len(root) - 36) % 4 == 0, "invalid q35 RSDT")
    children = [(address, table(address)) for address, in struct.iter_unpack("<I", root[36:])]
    by_signature = {raw[:4]: raw for _, raw in children}
    require({b"APIC", b"FACP", b"MCFG"} <= by_signature.keys(),
            "q35 RSDT lacks required APIC, FADT, or PCI configuration")
    config = by_signature[b"MCFG"]
    require(len(config) == 60 and struct.unpack_from("<QHBB", config, 44) == (0xB0000000, 0, 0, 255),
            "unexpected q35 PCI ECAM address or segment")
    map_length, map_address = struct.unpack_from("<II", info, 44)
    offset = map_address - BOOT_INFO
    types = list(struct.iter_unpack("<IQQI", info[offset:offset + map_length]))
    require((20, 0x70000, 0x90000, 2) in types, "ACPI area was not reserved in the Multiboot map")
    report = f"EBDA=0x9fc00 RSDT={root_address:#x} reserved=0x70000..0x100000\n"
    report += "".join(f"{raw[:4].decode()} {address:#x} checksum=0\n" for address, raw in children)
    (output / "acpi-check.log").write_text(report)
    print(report, end="")


def verify(output):
    image = output / "kernel.flat"
    require(hashlib.sha256(image.read_bytes()).hexdigest() == KERNEL_SHA256, "wrong v0.7 kernel input")
    trace = output / "reset.trace"
    with tempfile.TemporaryDirectory(prefix="resolute-loader-") as temp:
        temp = Path(temp)
        serial = temp / "com1"
        fw_file = str(image).replace(",", ",,")
        command = [
            os.environ.get("QEMU", "qemu-system-x86_64"),
            "-machine", "q35", "-global", "apic.vapic=off", "-accel", "tcg", "-cpu", "max", "-smp", "1", "-m", "32",
            "-nodefaults", "-display", "none", "-vga", "none", "-nic", "none",
            "-no-reboot", "-no-shutdown", "-bios", str(output / "bios.bin"),
            "-fw_cfg", "name=opt/resolute/kernel,file=" + fw_file,
            "-serial", f"file:{serial}", "-monitor", "none", "-qmp", "stdio", "-S",
            "-d", "cpu_reset,in_asm", "-D", str(trace),
        ]
        with (output / "qemu-stderr.log").open("wb") as stderr:
            with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr) as child:
                try:
                    qmp = Qmp(child)
                    qmp.record_roms(output)
                    qmp.execute("cont")
                    wait_trace(child, trace, KERNEL_ENTRY, serial)
                    qmp.execute("stop")
                    (output / "registers.log").write_text(qmp.registers())
                    info = dump_ram(qmp, BOOT_INFO, 4096, temp / "info")
                    (output / "boot-info.bin").write_bytes(info)
                    flags, = struct.unpack_from("<I", info)
                    require(flags == 0x245 and info[-1:] == b"K", "firmware did not finish its load checklist")
                    verify_acpi(qmp, temp, output, info)
                finally:
                    if child.poll() is None:
                        child.terminate()
                        try:
                            child.wait(timeout=3)
                        except subprocess.TimeoutExpired:
                            child.kill()
                            child.wait()
                    if serial.exists():
                        (output / "com1.log").write_bytes(serial.read_bytes())
    with trace.open(encoding="ascii", errors="replace") as log:
        for address in (0xFFFFFFF0, 0xFFFF2000, 0xFFFF3000, 0xFFFF3200, KERNEL_ENTRY):
            if not any(re.match(rf"(?i)^0x0*{address:x}:", line) for line in log):
                raise ValueError(f"startup path missed {address:#x}")
    print(f"q35 32 MiB reached Asterinas entry {KERNEL_ENTRY:#x} with Multiboot info at {BOOT_INFO:#x}")


def no_acpi(output):
    with tempfile.TemporaryDirectory(prefix="resolute-no-acpi-") as name:
        temp = Path(name)
        serial = temp / "com1"
        cmd = [
            os.environ.get("QEMU", "qemu-system-x86_64"), "-machine", "q35,acpi=off",
            "-global", "apic.vapic=off", "-accel", "tcg", "-cpu", "max", "-m", "32",
            "-nodefaults", "-display", "none", "-nic", "none", "-monitor", "none",
            "-serial", f"file:{serial}", "-bios", str(output / "bios.bin"),
            "-fw_cfg", "name=opt/resolute/kernel,file=" + str(output / "kernel.flat").replace(",", ",,"),
            "-qmp", "stdio", "-S",
        ]
        with (output / "no-acpi-stderr.log").open("wb") as stderr:
            with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr) as child:
                try:
                    monitor = Qmp(child)
                    monitor.execute("cont")
                    end = time.monotonic() + 4
                    while time.monotonic() < end and child.poll() is None:
                        if serial.exists() and serial.read_bytes():
                            break
                        time.sleep(0.02)
                    monitor.execute("stop")
                    seen = serial.read_bytes()
                    (output / "no-acpi-serial.log").write_bytes(seen)
                    require(seen == b"F", f"unexpected response when ACPI is disabled: {seen!r}")
                    handoff = dump_ram(monitor, 0x40E, 2, temp / "ebda")
                    require(handoff == bytes(2), "published EBDA pointer after a load failure")
                    info = dump_ram(monitor, BOOT_INFO, 4096, temp / "boot-info")
                    require(info[-1:] != b"K", "published kernel handoff after a load failure")
                    monitor.execute("quit")
                finally:
                    if child.poll() is None:
                        child.terminate()
                        child.wait(timeout=3)
    print("q35 ACPI-off: rejected before publishing the EBDA pointer and kernel handoff")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--pack-only", action="store_true")
    args = parser.parse_args()
    output = args.output.resolve()
    pack(output)
    if args.pack_only:
        print(f"Packed {output / 'bios.bin'} (QEMU not run)")
    else:
        verify(output)
        no_acpi(output)


if __name__ == "__main__":
    main()
