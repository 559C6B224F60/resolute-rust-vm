"""Decode and execute the actual shipped bytes using the limited AArch64/board model."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct
import sys
import tempfile
import zlib

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
from llvm_build import LLVM
from a64 import CPU, decode
from board import Board, InputConsumed, note


def run(firmware):
    raw = firmware.read_bytes()
    layout = json.loads(firmware.with_name('layout.json').read_text())
    digest = hashlib.sha256(raw).hexdigest()
    assert digest == layout['rom_sha256']
    decoder = LLVM()
    code = {}
    for start, length in [(0, layout['reset_bytes']), (layout['kernel_offset'], layout['kernel_bytes'])]:
        for index, text in enumerate(decoder.disassemble(raw[start:start + length], start)):
            code[start + 4 * index] = decode(text)
    visited, runs = set(), []
    def execute(label, commands, path, *expected, **params):
        board = Board(raw, commands, path, **params)
        cpu = CPU(board, code)
        try:
            while cpu.steps < 300000:
                cpu.step()
            raise RuntimeError('instruction budget exceeded')
        except InputConsumed:
            pass
        except Exception:
            print('model failed at', hex(cpu.pc - 4), code.get(cpu.pc - 4), 'serial', bytes(board.output)[-200:])
            raise
        output = board.output.decode('ascii')
        assert output.startswith('Resolute Rust / ARM64\r\narm64> ') and output.endswith('arm64> '), repr(output)
        for literal in expected:
            assert literal in output, (label, literal, output)
        assert {0,4,8,12,0x1000} <= cpu.visited
        visited.update(cpu.visited)
        runs.append({'case':label,'instructions_executed':cpu.steps,'unique_pc':len(cpu.visited),
                     'minimum_sp':hex(cpu.low_sp),'block_requests':board.requests,'serial':output})
        print('PASS', label, f'({cpu.steps} modelled instructions)')
        return board

    with tempfile.TemporaryDirectory(prefix='resolute-a64-test-') as temp:
        disk = Path(temp) / 'notes.raw'
        shutil.copyfile(ROOT / 'notes.raw', disk)
        pristine = disk.read_bytes()
        assert len(pristine) == 4096 and pristine == b'RSLTARM64NOTEv1\0' + bytes(4080)
        first = execute('save on private disk', b'arch\r\nmem\rdisk\rload\rsave first\r', disk,
                        '\r\naarch64\r\n', 'boot RAM bank: 32 MiB\r\n', 'private VirtIO block disk ready\r\n',
                        '\r\nempty\r\n','\r\nsaved\r\n')
        assert first.requests[-2:] == [(1,1),(4,0)] and note(disk.read_bytes(),1) == (1,b'first')
        second = execute('reopen read and replace', b'load\rsave second\r', disk, '\r\nfirst\r\n', '\r\nsaved\r\n')
        assert second.requests[-2:] == [(1,2),(4,0)] and note(disk.read_bytes(),2) == (2,b'second')
        execute('reopen newest record', b'load\r', disk, '\r\nsecond\r\n')
        after = bytearray(disk.read_bytes())
        assert after[:512] == pristine[:512] and after[1536:] == pristine[1536:]
        damaged = bytearray(after); damaged[2*512+16] ^= 0x20; disk.write_bytes(damaged)
        execute('CRC fallback',b'load\r',disk,'\r\nfirst\r\n')
        raw_note = bytearray(after[512:1024]); struct.pack_into('<I',raw_note,4,0xffffffff)
        struct.pack_into('<I',raw_note,12,zlib.crc32(raw_note[4:12]+b'first'))
        wrapped = bytearray(pristine); wrapped[512:1024] = raw_note; disk.write_bytes(wrapped)
        execute('generation wrap', b'save zero\rload\r',disk,'\r\nsaved\r\n','\r\nzero\r\n')
        assert note(disk.read_bytes(),2) == (0,b'zero')
        for label, image, read_only in [('foreign volume', b'X' * 4096, False), ('read-only volume', pristine, True),
                                         ('wrong capacity', pristine + bytes(512), False)]:
            disk.write_bytes(image)
            board = execute(label,b'disk\rsave x\r',disk,'private VirtIO block disk unavailable\r\n',
                            '\r\ndisk I/O failed\r\n',read_only=read_only)
            assert disk.read_bytes() == image and all(op == 0 for op,_ in board.requests)
        execute('console without disk / 16 MiB DTB',b'help\rmeX\x7fm\recho text\rload\r',None,
                'help  arch  mem  echo TEXT  disk  save TEXT  load  pwd  cd [DIR]  ls [PATH]  cat FILE\r\n','boot RAM bank: 16 MiB\r\n',
                '\r\ntext\r\n','\r\ndisk I/O failed\r\n',mib=16)
        execute('64 MiB DTB',b'mem\r',None,'boot RAM bank: 64 MiB\r\n',mib=64)
        execute('invalid DTB and overlong command',b'mem\r'+b'q'*121+b'\recho ok\r',None,
                'boot RAM bank unknown\r\n','line too long\r\n','\r\nok\r\n',dtb=bytes(40))
    return {'kind':'partial AArch64 instruction and peripheral model; not QEMU boot', 'rom_sha256':digest,
            'unique_addresses_executed':len(visited), 'total_decoded_instructions':len(code), 'runs':runs}


if __name__ == '__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--rom',type=Path,default=ROOT/'firmware/resolute-arm64.rom')
    p.add_argument('--report',type=Path)
    args=p.parse_args()
    if not __debug__: p.error('The model requires Python assertions to be enabled')
    result=run(args.rom)
    if args.report:
        args.report.write_text(json.dumps(result,indent=2)+'\n')
    print('MODEL ONLY', result['unique_addresses_executed'], 'unique ROM instruction addresses')
