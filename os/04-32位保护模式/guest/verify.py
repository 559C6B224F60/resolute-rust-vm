"""Verify the QEMU real-to-protected-mode handoff."""
from pathlib import Path
import re
import socket
import subprocess
import sys
import tempfile
import time


def exchange(sock, command=None):
    if command is not None:
        sock.sendall((command + "\n").encode())
    received = bytearray()
    while not received.endswith(b"(qemu) "):
        data = sock.recv(4096)
        if not data:
            raise RuntimeError("QEMU monitor disconnected")
        received.extend(data)
    return received.decode(errors="replace")


def connect(sock, path, child):
    deadline = time.monotonic() + 5
    while True:
        try:
            sock.connect(str(path))
            return
        except (FileNotFoundError, ConnectionRefusedError):
            if child.poll() is not None or time.monotonic() >= deadline:
                raise
            time.sleep(0.02)


def read_ram(sock, address, size="b"):
    observed = exchange(sock, f"xp /1{size}x {address:#x}")
    found = re.search(r"(?m)^\s*([0-9a-f]+):\s*(0x[0-9a-f]+)\s*$", observed)
    assert found and int(found[1], 16) == address, observed
    return int(found[2], 16)


output = Path(sys.argv[1]).resolve()
segments = [("firmware", 0x2000, 0x3000), ("protected", 0x3000, 0xfff0), ("reset", 0xfff0, 0x10000)]
rom = bytearray(b"\xff" * 65536)
for name, offset, end in segments:
    section = (output / f"{name}.bin").read_bytes()
    assert 0 < len(section) <= end - offset
    rom[offset:offset + len(section)] = section
(output / "bios.bin").write_bytes(rom)
trace = output / "reset.trace"
with tempfile.TemporaryDirectory(prefix="resolute-port-io-") as directory:
    temp = Path(directory)
    monitor = temp / "monitor"
    serial = [temp / "com1", temp / "com2"]
    command = [
        "qemu-system-x86_64", "-machine", "q35", "-accel", "tcg", "-cpu", "max",
        "-smp", "1", "-m", "32", "-nodefaults", "-display", "none", "-vga", "none",
        "-nic", "none", "-no-reboot", "-bios", str(output / "bios.bin"),
        "-serial", f"file:{serial[0]}", "-serial", f"file:{serial[1]}",
        "-monitor", f"unix:{monitor},server=on,wait=off", "-S",
        "-d", "cpu_reset,in_asm", "-D", str(trace),
    ]
    with subprocess.Popen(command, stderr=subprocess.DEVNULL) as child:
        try:
            with socket.socket(socket.AF_UNIX) as sock:
                sock.settimeout(4)
                connect(sock, monitor, child)
                exchange(sock)
                exchange(sock, "cont")
                active = serial[0]
                deadline = time.monotonic() + 4
                while time.monotonic() < deadline and active.stat().st_size == 0:
                    time.sleep(0.025)
                exchange(sock, "stop")
                observed = [path.read_bytes() for path in serial]
                assert observed == [b"P", b""], observed
                transition = read_ram(sock, 0x500)
                protected = read_ram(sock, 0x504)
                gdtr_limit = read_ram(sock, 0x620, "h")
                gdtr_base = read_ram(sock, 0x622, "w")
                registers = exchange(sock, "info registers")
                (output / "registers.log").write_text(registers)
                cs = re.search(r"CS\s*=0008 00000000 ffffffff ([0-9a-f]+)", registers, re.I)
                ds = re.search(r"DS\s*=0010 00000000 ffffffff [0-9a-f]+", registers, re.I)
                ss = re.search(r"SS\s*=0010 00000000 ffffffff ([0-9a-f]+)", registers, re.I)
                es = re.search(r"ES\s*=0010 00000000 ffffffff [0-9a-f]+", registers, re.I)
                gdtr = re.search(r"GDT=\s+00000600 00000017", registers, re.I)
                cr0 = int(re.search(r"CR0=([0-9a-f]+)", registers, re.I)[1], 16)
                eip = int(re.search(r"EIP=([0-9a-f]+)", registers, re.I)[1], 16)
                esp = int(re.search(r"ESP=([0-9a-f]+)", registers, re.I)[1], 16)
                assert cs and ds and ss and es and gdtr, registers
                assert int(cs[1], 16) & 0x00400000 and int(ss[1], 16) & 0x00400000
                gdt = [(read_ram(sock, address, "w"), read_ram(sock, address + 4, "w"))
                       for address in (0x600, 0x608, 0x610)]
                assert gdt[0] == (0, 0)
                assert gdt[1][0] == 0xffff and (gdt[1][1] & ~0x100) == 0x00cf9a00
                assert gdt[2][0] == 0xffff and (gdt[2][1] & ~0x100) == 0x00cf9200
                (output / "gdt-ram.log").write_text("\n".join(
                    f"{low:08x} {high:08x}" for low, high in gdt
                ) + "\n")
                assert cr0 & 1 and not cr0 & 0x80000000
                end = 0xffff3000 + (output / "protected.bin").stat().st_size
                assert 0xffff3000 <= eip < end and esp == 0x7800
                assert (transition, protected) == (ord("T"), ord("P"))
                assert (gdtr_base, gdtr_limit) == (0x600, 0x17)
        finally:
            child.terminate()
            child.wait(timeout=5)

instructions = trace.read_text()
boot = instructions.split("0xfffffff0:", 1)[0]
reset_cr0 = int(re.findall(r"CR0=([0-9a-f]+)", boot, re.I)[-1], 16)
assert reset_cr0 & 1 == 0 and cr0 == reset_cr0 | 1
assert "0xfffffff0:" in instructions
assert "0xffff2000:" in instructions
assert "0xffff3000:" in instructions
assert re.search(r"(?m)^0xffff2[0-9a-f]+:.*lgdt", instructions)
assert re.search(r"(?m)^0xffff2[0-9a-f]+:.*ljmp", instructions)
assert re.search(r"(?m)^0xffff3[0-9a-f]+:.*out", instructions)
print(f"CR0={reset_cr0:#010x}->{cr0:#010x} CS=0x0008 EIP={eip:#010x} DS=ES=SS=0x0010 ESP={esp:#06x}")
print(f"GDTR={gdtr_base:#06x}:{gdtr_limit:#06x} RAM={transition:02x}/{protected:02x} COM1={observed[0].hex()} COM2=empty")
