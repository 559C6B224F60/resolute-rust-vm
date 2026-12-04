"""Verify the separate real-mode stack and Rust firmware entry."""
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


reset_file, firmware_file, output = sys.argv[1:]
output = Path(output).resolve()
reset = Path(reset_file).read_bytes()
firmware = Path(firmware_file).read_bytes()
assert 0 < len(reset) <= 16
assert 0 < len(firmware) <= 0xfff0 - 0x2000

# Linker addresses are offsets within the boot code segment.
rom = bytearray(b"\xff" * 65536)
rom[0x2000:0x2000 + len(firmware)] = firmware
rom[0xfff0:0xfff0 + len(reset)] = reset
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
                assert observed == [b"S", b""], observed
                checkpoint = read_ram(sock, 0x500)
                return_address = read_ram(sock, 0x6ffc, "w")
                registers = exchange(sock, "info registers")
                assert int(re.search(r"ESP=([0-9a-fA-F]+)", registers)[1], 16) == 0x6ffc
                assert re.search(r"CS\s*=f000 ffff0000", registers, re.I)
                assert re.search(r"SS\s*=0000 00000000", registers, re.I)
                assert checkpoint == ord("S") and return_address == 0xfffc
                (output / "registers.log").write_text(registers)
        finally:
            child.terminate()
            child.wait(timeout=5)

instructions = trace.read_text()
assert "0xfffffff0:" in instructions
assert re.search(r"(?m)^0xfffffff6:.*call", instructions)
assert "0xffff2000:" in instructions
assert re.search(r"(?m)^0xffff200a:.*out", instructions)
print(f"reset bytes={len(reset)} firmware bytes={len(firmware)}")
print(f"reset=0xfffffff0 CALL=0xfffffff6 firmware=0xffff2000 checkpoint={checkpoint:02x}")
print(f"ESP=0x6ffc return EIP=0x{return_address:x} COM1={observed[0].hex()} COM2=empty")
