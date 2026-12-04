"""Match executed blocks with the selected BIOS and option ROM files."""
from pathlib import Path
import re
import sys

audit, release, qemu_data = (Path(arg).resolve() for arg in sys.argv[1:])
pattern = re.compile(r'^(0x[0-9a-f]+):\s+((?:[a-f0-9]{2} )+)', re.M)
for mode, files in (
    ('direct', [('bios-256k.bin', qemu_data, True),
                ('vgabios-stdvga.bin', qemu_data, False),
                ('multiboot_dma.bin', qemu_data, False)]),
    ('uefi', [('OVMF_CODE_4M.fd', release/'firmware', True),
              ('vgabios-stdvga.bin', qemu_data, False)]),
):
    trace = (audit/f'{mode}-instructions.full').read_text()
    instructions = [(int(m[1], 16), bytes.fromhex(m[2])) for m in pattern.finditer(trace)]
    for file, folder, is_reset in files:
        b = (folder/file).read_bytes()
        from hashlib import sha256
        sha = sha256(b).hexdigest()
        if is_reset:
            address, cpu_bytes = next((addr, code) for addr, code in instructions if addr == 0xfffffff0)
            assert b[-16:].startswith(cpu_bytes), (mode, file)
            print(f'{mode} {file} {sha}\n  reset 0x{address:08x}: {cpu_bytes.hex()} matches last 16-byte region')
            continue
        first_match = None
        for i, (address, code) in enumerate(instructions):
            if not 0x000C0000 <= address < 0x000F0000:
                continue
            end = address + len(code)
            for following, more in instructions[i+1:i+17]:
                if following != end:
                    break
                code += more
                end += len(more)
                if len(code) >= 25:
                    break
            if len(code) < 25:
                continue
            start = b.find(code)
            if start >= 0 and b.find(code,start+1) < 0:
                physical_assuming_rom_start = address - start
                if physical_assuming_rom_start % 512 == 0:
                    first_match = (address, start, code, physical_assuming_rom_start)
                    break
        print(f'{mode} {file} {sha}')
        if first_match:
            address, start, code, rom_base = first_match
            print(f'  instruction bytes match at physical 0x{address:08x}, ROM offset 0x{start:x}, inferred base 0x{rom_base:08x}: {code.hex()}')
        else:
            print('  no matching 25-byte executed block at 0xc0000..0xeffff using this test')
        if mode == 'direct':
            assert first_match, file
    assert any(addr == 0x1001248 for addr,_ in instructions)
    print('  kernel entry 0x01001248 executed')
