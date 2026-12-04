"""Check the fw_cfg DMA signature or rejection in a 32 MiB q35 VM."""
import argparse
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "07-64位长模式/guest"))
from verify import Qmp, dump_ram, register, require

SLOTS = {
    "firmware": (0x2000, 0x3000),
    "protected": (0x3000, 0x3200),
    "dma": (0x3200, 0x4000),
    "reset": (0xFFF0, 0x10000),
}
ROM_BASE = 0xFFFF0000
DESCRIPTOR = 0x19000
RESULT = 0x19100
CHECKPOINT = 0x50C


def pack(output):
    allocated = {
        name for name, size in re.findall(
            r"(?m)^\s*\d+\s+\.(\S+)\s+([0-9a-f]+)[^\n]*\n[^\n]*\bALLOC\b",
            (output / "sections.log").read_text(),
        ) if int(size, 16)
    }
    require(allocated == SLOTS.keys(), f"unexpected allocated sections: {allocated}")
    rom = bytearray(b"\xff" * 65536)
    for name, (start, end) in SLOTS.items():
        code = (output / f"{name}.bin").read_bytes()
        require(0 < len(code) <= end - start, f"out-of-bounds ROM section {name}")
        rom[start:start + len(code)] = code
    (output / "bios.bin").write_bytes(rom)


def verify(output, variant):
    marker = b"D" if variant == "signature" else b"E"
    trace = output / "reset.trace"
    with tempfile.TemporaryDirectory(prefix="resolute-dma-") as work:
        work = Path(work)
        serial = work / "com1"
        command = [
            os.environ.get("QEMU", "qemu-system-x86_64"),
            "-machine", "q35", "-global", "apic.vapic=off", "-accel", "tcg", "-cpu", "max", "-smp", "1", "-m", "32",
            "-nodefaults", "-display", "none", "-vga", "none", "-nic", "none", "-no-reboot",
            "-bios", str(output / "bios.bin"), "-serial", f"file:{serial}", "-monitor", "none",
            "-qmp", "stdio", "-S", "-d", "cpu_reset,in_asm", "-D", str(trace),
        ]
        with (output / "qemu-stderr.log").open("wb") as stderr:
            with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr) as child:
                try:
                    qmp = Qmp(child)
                    qmp.record_roms(output)
                    qmp.execute("cont")
                    deadline = time.monotonic() + 4
                    while time.monotonic() < deadline and child.poll() is None:
                        if serial.exists() and serial.stat().st_size and register(qmp.registers(), "HLT") == 1:
                            break
                        time.sleep(0.02)
                    qmp.execute("stop")
                    registers = qmp.registers()
                    (output / "registers.log").write_text(registers)
                    require(register(registers, "HLT") == 1 and register(registers, "CPL") == 0,
                            "probe did not halt in ring 0")
                    require(register(registers, "CR0") & 0x80000001 == 1 and register(registers, "CS") == 8,
                            "probe did not remain in 32-bit protected mode")
                    eip = register(registers, "EIP")
                    require(ROM_BASE + 0x3200 <= eip < ROM_BASE + 0x3200 + (output / "dma.bin").stat().st_size,
                            f"EIP outside the DMA probe: {eip:#x}")
                    landed = dump_ram(qmp, CHECKPOINT, 1, work / "mark")
                    descriptor = dump_ram(qmp, DESCRIPTOR, 16, work / "descriptor")
                    payload = dump_ram(qmp, RESULT, 4, work / "payload")
                    (output / "dma-ram.bin").write_bytes(descriptor + payload)
                    control, count, destination = struct.unpack(">IIQ", descriptor)
                    require((control, count, destination) == (0, 4, RESULT), "DMA did not complete: " + descriptor.hex())
                    require(landed == marker and serial.read_bytes() == marker, "checkpoint or serial marker differs")
                    if variant == "signature":
                        require(payload == b"QEMU", f"wrong fw_cfg signature: {payload!r}")
                    else:
                        bitmap, = struct.unpack("<I", payload)
                        require(payload != b"QEMU" and bitmap & 3 == 3, f"wrong fw_cfg revision bitmap: {bitmap:#x}")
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

    found = 0
    instructions = trace.read_text()
    for address in (0xFFFFFFF0, 0xFFFF2000, 0xFFFF3000, 0xFFFF3200):
        entry = re.compile(rf"(?im)^0x0*{address:x}:").search(instructions, found)
        require(entry is not None, f"missing startup step {address:#x}")
        found = entry.end()
    print(f"q35 32 MiB {variant}: marker={marker.decode()} DMA={payload.hex()} EIP={eip:#x}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("variant", choices=("signature", "wrong-key"))
    parser.add_argument("--pack-only", action="store_true")
    args = parser.parse_args()
    output = args.output.resolve()
    pack(output)
    if args.pack_only:
        print(f"Packed {output / 'bios.bin'} (QEMU not run)")
    else:
        verify(output, args.variant)


if __name__ == "__main__":
    main()
