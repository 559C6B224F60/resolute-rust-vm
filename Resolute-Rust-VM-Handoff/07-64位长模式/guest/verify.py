"""Pack the linked Rust sections and verify the QEMU x86-64 cold boot."""
import argparse
import json
import os
from pathlib import Path
import re
import select
import struct
import subprocess
import tempfile
import time

SLOTS = {
    "firmware": (0x2000, 0x3000),
    "protected": (0x3000, 0x3200),
    "paging": (0x3200, 0x3F00),
    "switch": (0x3F00, 0x4000),
    "long": (0x4000, 0x5000),
    "reset": (0xFFF0, 0x10000),
}
ROM_BASE = 0xFFFF0000
BOOTSTRAP_BASE = 0x500
BOOTSTRAP_SIZE = 0x1A6
TABLE_BASE = 0x10000
TABLE_SIZE = 5 * 4096


def require(condition, message):
    if not condition:
        raise ValueError(message)


def pack_rom(output):
    for bits, expected in [(32, set(SLOTS) - {"long"}), (64, {"long"})]:
        sections = (output / f"sections-{bits}.log").read_text()
        allocated = {
            name.lstrip(".")
            for name, size in re.findall(
                r"(?m)^\s*\d+\s+(\.[^\s]+)\s+([0-9a-f]+)[^\n]*\n[^\n]*\bALLOC\b",
                sections,
            )
            if int(size, 16)
        }
        require(allocated == expected, f"ELF{bits} allocated sections {allocated}, expected {expected}")

    rom = bytearray(b"\xff" * 0x10000)
    for name, (start, end) in SLOTS.items():
        data = (output / f"{name}.bin").read_bytes()
        require(0 < len(data) <= end - start, f"invalid length {len(data)} for ROM section {name}")
        rom[start : start + len(data)] = data
    (output / "bios.bin").write_bytes(rom)


class Qmp:
    def __init__(self, child):
        self.stdin = child.stdin
        self.stdout = child.stdout
        self.pending = b""
        self.sequence = 0
        require("QMP" in self.receive(time.monotonic() + 5), "missing QMP greeting")
        self.execute("qmp_capabilities")

    def receive(self, deadline):
        while b"\n" not in self.pending:
            if not select.select([self.stdout], [], [], max(0, deadline - time.monotonic()))[0]:
                raise TimeoutError("timed out reading QMP")
            chunk = os.read(self.stdout.fileno(), 8192)
            if not chunk:
                raise RuntimeError("QEMU closed its QMP output")
            self.pending += chunk
        line, self.pending = self.pending.split(b"\n", 1)
        return json.loads(line)

    def execute(self, command, arguments=None):
        self.sequence += 1
        request = {"execute": command, "id": self.sequence}
        if arguments is not None:
            request["arguments"] = arguments
        self.stdin.write(json.dumps(request).encode("ascii") + b"\n")
        self.stdin.flush()
        deadline = time.monotonic() + 4
        while True:
            response = self.receive(deadline)
            if "event" in response:
                continue
            require(response.get("id") == self.sequence, f"unexpected QMP response to {command}: {response}")
            if "error" in response:
                raise RuntimeError(f"QMP {command} failed: {response['error']}")
            return response["return"]

    def record_roms(self, output):
        listing = self.execute("human-monitor-command", {"command-line": "info roms"})
        (output / "qemu-roms.log").write_text(listing)
        require("kvmvapic.bin" not in listing, "unexpected auxiliary APIC ROM")

    def registers(self):
        return self.execute("human-monitor-command", {"command-line": "info registers"})


def dump_ram(qmp, address, size, path):
    qmp.execute("pmemsave", {"val": address, "size": size, "filename": str(path)})
    data = path.read_bytes()
    require(len(data) == size, f"truncated QEMU dump at {address:#x}: {len(data)}/{size}")
    return data


def register(registers, name):
    found = re.search(rf"\b{name}\s*=\s*([0-9a-f]+)\b", registers, re.I)
    if found is None:
        raise ValueError(f"QEMU register {name} missing")
    return int(found[1], 16)


def verify_registers(registers, long_size):
    cr0, cr3, cr4, efer, rip, rsp = (
        register(registers, name) for name in ("CR0", "CR3", "CR4", "EFER", "RIP", "RSP")
    )
    require(cr0 & 0x80010001 == 0x80010001, f"CR0 lacks PG, WP or PE: {cr0:#x}")
    require(cr4 & 0x1020 == 0x20, f"CR4 must enable PAE with five-level paging off: {cr4:#x}")
    require(cr3 == TABLE_BASE, f"CR3 points outside expected PML4: {cr3:#x}")
    require(efer & 0x500 == 0x500, f"EFER lacks LMA or LME: {efer:#x}")
    cs = re.search(r"\bCS\s*=0018\s+[0-9a-f]+\s+[0-9a-f]+\s+([0-9a-f]+)", registers, re.I)
    require(cs and int(cs[1], 16) & 0x00600000 == 0x00200000, "expected selector 0x18 with CS.L=1 and CS.D=0")
    require(re.search(r"\bGDT=\s+0*680\s+0*1f\b", registers, re.I), "unexpected GDTR base or limit")
    require(ROM_BASE + 0x4000 <= rip < ROM_BASE + 0x4000 + long_size, f"RIP outside long section: {rip:#x}")
    require(rsp == 0x77F8 and register(registers, "HLT") == 1, f"unexpected stack or idle state: RSP={rsp:#x}")
    require(register(registers, "CPL") == 0, "expected ring 0")
    return f"CR0={cr0:#010x} CR3={cr3:#010x} CR4={cr4:#010x} EFER={efer:#06x} CS=0x18 RIP={rip:#018x} RSP={rsp:#06x}"


def verify_memory(bootstrap, tables):
    require(len(bootstrap) == BOOTSTRAP_SIZE, "invalid bootstrap RAM dump size")
    require(len(tables) == TABLE_SIZE, "invalid page table dump size")
    markers = bytes(bootstrap[offset] for offset in (0, 4, 8))
    require(markers == b"TPL", f"unexpected RAM checkpoints: {markers!r}")
    null, code32, data32, code64, limit, gdt = struct.unpack_from("<QQQQHI", bootstrap, 0x180)
    require((gdt, limit) == (0x680, 0x1F), f"unexpected GDTR image: {gdt:#x}:{limit:#x}")
    accessed = 1 << 40
    descriptors = (null, code32 & ~accessed, data32 & ~accessed, code64 & ~accessed)
    expected_descriptors = (0, 0x00CF9A000000FFFF, 0x00CF92000000FFFF, 0x00209A0000000000)
    require(descriptors == expected_descriptors, f"unexpected GDT descriptors: {descriptors!r}")

    expected = {
        0x10000: 0x11003,
        0x11000: 0x12003,
        0x11018: 0x13003,
        0x12000: 0x83,
        0x13FF8: 0x14003,
    }
    expected.update({0x14F80 + page * 8: (ROM_BASE + page * 0x1000) | 1 for page in range(16)})
    lines = []
    for index, (actual,) in enumerate(struct.iter_unpack("<Q", tables)):
        address = TABLE_BASE + index * 8
        value = expected.get(address, 0)
        # A may change on mapped paths. D is allowed only on the writable leaf.
        allowed = 0x60 if address == 0x12000 else (0x20 if value else 0)
        require(actual & ~allowed == value,
                f"page table entry at {address:#x}: got {actual:#018x}, expected {value:#018x} (dynamic bits {allowed:#x})")
        if value:
            lines.append(f"{address:#07x} {actual:#018x}")
    lines.append(f"checked {len(tables) // 8} entries, {len(expected)} present")
    return "\n".join(lines)


def verify_trace(trace):
    begin = 0
    for address in (0xFFFFFFF0, 0xFFFF2000, 0xFFFF3000, 0xFFFF3200, 0xFFFF3F00, 0xFFFF4000):
        marker = re.compile(rf"(?im)^0x0*{address:x}:").search(trace, begin)
        if marker is None:
            raise ValueError(f"entry {address:#x} missing after previous boot stage")
        begin = marker.end()


def verify_cpu(output):
    trace = output / "reset.trace"
    with tempfile.TemporaryDirectory(prefix="resolute-m05-") as directory:
        temp = Path(directory)
        serial = [temp / "com1", temp / "com2"]
        command = [
            os.environ.get("QEMU", "qemu-system-x86_64"),
            "-machine", "q35", "-global", "apic.vapic=off", "-accel", "tcg", "-cpu", "max",
            "-smp", "1", "-m", "32", "-nodefaults", "-display", "none", "-vga", "none",
            "-nic", "none", "-no-reboot", "-bios", str(output / "bios.bin"),
            "-serial", f"file:{serial[0]}", "-serial", f"file:{serial[1]}",
            "-monitor", "none", "-qmp", "stdio", "-S",
            "-d", "cpu_reset,in_asm", "-D", str(trace),
        ]
        with (output / "qemu-stderr.log").open("wb") as stderr:
            with subprocess.Popen(
                command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr,
            ) as child:
                try:
                    qmp = Qmp(child)
                    qmp.record_roms(output)
                    qmp.execute("cont")
                    deadline = time.monotonic() + 4
                    while time.monotonic() < deadline and child.poll() is None:
                        if serial[0].exists() and serial[0].stat().st_size:
                            registers = qmp.registers()
                            if register(registers, "HLT") == 1:
                                break
                        time.sleep(0.02)
                    qmp.execute("stop")
                    registers = qmp.registers()
                    (output / "registers.log").write_text(registers)
                    observed = [path.read_bytes() for path in serial]
                    require(observed == [b"L", b""], f"unexpected COM1/COM2: {observed!r}")
                    state = verify_registers(registers, (output / "long.bin").stat().st_size)
                    bootstrap = dump_ram(qmp, BOOTSTRAP_BASE, BOOTSTRAP_SIZE, temp / "bootstrap.bin")
                    tables = dump_ram(qmp, TABLE_BASE, TABLE_SIZE, temp / "tables.bin")
                    (output / "bootstrap-ram.bin").write_bytes(bootstrap)
                    (output / "paging-ram.bin").write_bytes(tables)
                    (output / "paging-ram.log").write_text(verify_memory(bootstrap, tables) + "\n")
                finally:
                    if child.poll() is None:
                        child.terminate()
                        try:
                            child.wait(timeout=3)
                        except subprocess.TimeoutExpired:
                            child.kill()
                            child.wait()
                    for index, path in enumerate(serial, start=1):
                        if path.exists():
                            (output / f"com{index}.log").write_bytes(path.read_bytes())

    verify_trace(trace.read_text())
    print(state)
    print("cold boot: RAM=TPL COM1=4c COM2=empty HLT=1 guest RAM=32MiB")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="directory containing linked M05 sections")
    parser.add_argument("--pack-only", action="store_true", help="write the ROM without running QEMU")
    args = parser.parse_args()
    output = args.output.resolve()
    pack_rom(output)
    if args.pack_only:
        print(f"Packed {output / 'bios.bin'} (cold boot not run)")
    else:
        verify_cpu(output)


if __name__ == "__main__":
    main()
