"""Verify the compiled ROM after a cold q35 CPU reset."""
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


def read_byte(sock, address):
    observed = exchange(sock, f"xp /1bx {address:#x}")
    found = re.search(r"(?m)^\s*([0-9a-f]+):\s*(0x[0-9a-f]{2})\s*$", observed)
    assert found and int(found[1], 16) == address, observed
    return int(found[2], 16)


binary, output, expected_port, expected_byte = sys.argv[1:]
output = Path(output).resolve()
reset = Path(binary).read_bytes()
port, value = int(expected_port, 0), int(expected_byte, 0)
assert port in (0x3F8, 0x2F8)
assert 0 < len(reset) <= 16

# The ROM loader uses bytes from the compiled section verbatim and fills the rest
# with erased ROM. There is no helper firmware or preloaded guest program.
rom = bytes([0xFF]) * 65520 + reset.ljust(16, b"\xff")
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
                active = serial[0 if port == 0x3F8 else 1]
                deadline = time.monotonic() + 4
                while time.monotonic() < deadline and active.stat().st_size == 0:
                    time.sleep(0.025)
                exchange(sock, "stop")
                observed = [path.read_bytes() for path in serial]
                expected = [bytes([value]), b""] if port == 0x3F8 else [b"", bytes([value])]
                assert observed == expected, observed
                checkpoint = read_byte(sock, 0x500)
                port_ram = read_byte(sock, port)
                assert checkpoint == ord("R") and port_ram == 0, (checkpoint, port_ram)
        finally:
            child.terminate()
            child.wait(timeout=5)

instructions = trace.read_text()
assert "0xfffffff0:" in instructions
assert re.search(r"(?m)^0x[f]{7}[0-9a-f]:\s+.*\boutb?\b", instructions)
print(f"reset=0xfffffff0 code_bytes={len(reset)} checkpoint=0x{checkpoint:02x} port_ram=0x{port_ram:02x}")
print(f"port=0x{port:04x} COM1={observed[0].hex() or 'empty'} COM2={observed[1].hex() or 'empty'}")
