"""Boot a 64 KiB ROM with exactly the provided reset code and sample RAM."""
import socket
import subprocess
import sys
import tempfile
from pathlib import Path

def monitor(sock, request):
    sock.sendall((request + '\n').encode())
    output = b''
    while not output.endswith(b'(qemu) '):
        block = sock.recv(4096)
        if not block:
            raise RuntimeError('QEMU monitor disconnected')
        output += block
    return output.decode(errors='replace')

mode, reset, evidence = sys.argv[1:]
reset, evidence = Path(reset).resolve(), Path(evidence).resolve()
machine_code = reset.read_bytes()
if not 0 < len(machine_code) <= 16:
    raise ValueError(f'{len(machine_code)} code bytes cannot fit at the reset vector')
with tempfile.TemporaryDirectory(prefix='resolute-reset-') as tmp:
    folder = Path(tmp)
    rom = folder / 'bios.bin'
    rom.write_bytes(bytes([0xff]) * 65520 + machine_code + bytes([0xff]) * (16 - len(machine_code)))
    mon = folder / 'mon'
    serial = folder / 'serial'
    trace = evidence / f'reset-{mode}.trace'
    with subprocess.Popen(['qemu-system-x86_64','-machine','q35','-accel','tcg',
                           '-cpu','max','-smp','1','-m','32','-nodefaults',
                           '-display','none','-vga','none','-nic','none',
                           '-no-reboot','-bios',str(rom),'-serial',f'file:{serial}',
                           '-monitor',f'unix:{mon},server=on,wait=off','-S',
                           '-d','cpu_reset,in_asm','-D',str(trace)]) as guest:
        with socket.socket(socket.AF_UNIX) as sock:
            sock.settimeout(3)
            try:
                # Popen starts asynchronously. Retry only until QEMU exposes the monitor.
                import time
                deadline = time.monotonic() + 5
                while True:
                    try:
                        sock.connect(str(mon))
                        break
                    except (FileNotFoundError, ConnectionRefusedError):
                        if guest.poll() is not None or time.monotonic() >= deadline:
                            raise
                        time.sleep(0.02)
                greeting = b''
                while not greeting.endswith(b'(qemu) '):
                    greeting += sock.recv(4096)
                monitor(sock, 'cont')
                time.sleep(0.15)
                monitor(sock, 'stop')
                mem500 = monitor(sock, 'xp /1bx 0x500')
                mem3f8 = monitor(sock, 'xp /1bx 0x3f8')
                data = serial.read_bytes()
                print(f'{mode}: reset bytes {machine_code.hex()}')
                print(mem500.split('\r\n')[-2])
                print(mem3f8.split('\r\n')[-2])
                print(f'serial length={len(data)} bytes hex={data.hex()}')
                if mode == 'rust':
                    assert '0x52' in mem500 and '0x58' in mem3f8 and not data
                else:
                    assert '0x00' in mem3f8 and data == b'X'
            finally:
                guest.terminate()
                guest.wait(timeout=5)
    assert '0xfffffff0:' in trace.read_text(), 'Did not execute at the reset vector'
