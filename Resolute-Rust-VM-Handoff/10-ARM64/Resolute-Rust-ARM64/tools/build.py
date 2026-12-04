"""Cross-compile both parts of the ARM64 ROM from the supplied Rust sources."""
import argparse
import ast
import ctypes
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tarfile
import tempfile

from llvm_build import LLVM, lower_reset, section_text

ROOT = Path(__file__).resolve().parents[1]
TARGET = 'aarch64-unknown-none-softfloat'
KERNEL = 0x1000
STRINGS = 0x10000
ROOT_ARCHIVE = 0x10400
STACK_BOTTOM = 0x403f9000
STACK_TOP = 0x40400000


def messages():
    constants, data = [], bytearray()
    seen = set()
    for line in (ROOT/'data/messages.txt').read_text().splitlines():
        key, literal = line.split('=',1)
        if not re.fullmatch(r'[A-Z][A-Z_0-9]*',key) or key in seen:
            raise ValueError(f'invalid/duplicate constant {key}')
        seen.add(key)
        value = ast.literal_eval('b"'+literal+'"')
        if b'\0' in value:
            raise ValueError('NUL in flash message')
        constants.append(f'const {key}: u32 = {STRINGS + len(data)};\n')
        data.extend(value+b'\0')
    return ''.join(constants),bytes(data)


def root_archive():
    output = io.BytesIO()
    source = ROOT/'rootfs'
    with tarfile.open(mode='w', fileobj=output, format=tarfile.USTAR_FORMAT) as archive:
        for path in sorted(source.rglob('*')):
            relative = path.relative_to(source).as_posix()
            if not relative.isascii() or len(relative) >= 100 or path.is_symlink():
                raise ValueError(f'unsupported root archive path: {relative}')
            member = tarfile.TarInfo(relative)
            if path.is_dir():
                member.type = tarfile.DIRTYPE
                member.mode = 0o755
                archive.addfile(member)
            elif path.is_file():
                payload = path.read_bytes()
                member.mode = 0o444
                member.size = len(payload)
                archive.addfile(member,io.BytesIO(payload))
            else:
                raise ValueError(f'unsupported inode {relative}')
    return output.getvalue()


def extract_kernel(path):
    data = path.read_bytes()
    if data[:7] != b'\x7fELF\x02\x01\x01' or struct.unpack_from('<HH',data,16) != (2,183):
        raise ValueError('expected AArch64 executable')
    entry, offset = struct.unpack_from('<QQ',data,24)
    step, count = struct.unpack_from('<HH',data,54)
    if entry != KERNEL or step != 56:
        raise ValueError('unexpected payload ELF entry')
    headers = [struct.unpack_from('<IIQQQQQQ',data,offset+i*step) for i in range(count)]
    segment, = [header for header in headers if header[0] == 1]
    _,flags,source,virt,phys,filesz,memsz,_ = segment
    if (flags,virt,phys) != (5,KERNEL,KERNEL) or filesz != memsz or source+filesz > len(data):
        raise ValueError('unexpected payload ELF load segment')
    return data[source:source+filesz]


def check_reset(assembly):
    if len(assembly) != 4:
        raise ValueError(f'unexpected reset shape {assembly}')
    for index, expected in ((0,STACK_TOP),(2,KERNEL)):
        move = re.fullmatch(r'mov w(\d+), #(0x[0-9a-f]+|\d+)',assembly[index])
        if not move or int(move[2],0) != expected:
            raise ValueError('reset address differs from layout')
        consumer = ('mov sp, x' if index==0 else 'br x') + move[1]
        if assembly[index+1] != consumer:
            raise ValueError('reset data flow changed')


def build(output, rustc):
    version = subprocess.check_output([rustc,'-vV'],text=True)
    sysroot = Path(subprocess.check_output([rustc,'--print','sysroot'],text=True).strip())
    host = re.search(r'^host: (.+)$',version,re.M)[1]
    linker = sysroot/'lib/rustlib'/host/'bin'/('rust-lld.exe' if os.name=='nt' else 'rust-lld')
    candidates = sorted((sysroot/'lib').glob('libLLVM.so.*-rust-*'))
    library = os.environ.get('RESOLUTE_LLVM') or (str(candidates[0]) if candidates else None)
    llvm = LLVM(library)
    major, minor, patch = (ctypes.c_uint() for _ in range(3))
    llvm.lib.LLVMGetVersion(ctypes.byref(major),ctypes.byref(minor),ctypes.byref(patch))
    constants, strings = messages()
    archive = root_archive()
    constants += f"const ROOT_ARCHIVE: u32 = {ROOT_ARCHIVE};\nconst ROOT_ARCHIVE_SIZE: u32 = {len(archive)};\n"
    with tempfile.TemporaryDirectory(prefix='resolute-arm-') as name:
        work = Path(name)
        common = ['--crate-type=lib','--edition=2024','--target',TARGET,'-Copt-level=s',
                  '-Cpanic=abort','-Ccodegen-units=1','-Coverflow-checks=no','-Crelocation-model=static',
                  '--remap-path-prefix',str(ROOT)+'=/resolute','--remap-path-prefix',str(work)+'=/build']
        generated = work/'messages.rs'; generated.write_text(constants)
        source_ir = work/'reset.rust.ll'; reset_obj = work/'reset.o'
        subprocess.run([rustc,ROOT/'src/reset.rs',*common,f'--emit=llvm-ir={source_ir}'],check=True)
        reset_ir = lower_reset(source_ir.read_text(),STACK_BOTTOM,KERNEL)
        (work/'reset.target.ll').write_text(reset_ir)
        llvm.emit(reset_ir,reset_obj)
        reset = section_text(reset_obj,'reset')
        assembly = llvm.disassemble(reset); check_reset(assembly)
        obj, elf, kernel_ir = work/'kernel.o',work/'kernel.elf',work/'kernel.ll'
        subprocess.run([rustc,ROOT/'src/kernel.rs',*common,f'--emit=obj={obj},llvm-ir={kernel_ir}'],
                       check=True,env={**os.environ,'RESOLUTE_MESSAGES_RS':str(generated)})
        for ir in (source_ir.read_text(),kernel_ir.read_text(),reset_ir):
            if re.search(r'(?m)^module asm\b|\b(?:call|invoke)\b[^\n]*\basm\b',ir):
                raise ValueError('guest IR contains inline or module assembly')
        subprocess.run([linker,'-flavor','gnu','-T',ROOT/'tools/kernel.ld','--gc-sections','--no-undefined',
                        '--build-id=none','-o',elf,obj],check=True)
        body = extract_kernel(elf)
        if len(reset)>KERNEL or not body or KERNEL+len(body)>STRINGS:
            raise ValueError('overlapping flash regions')
        if STRINGS+len(strings)>ROOT_ARCHIVE:
            raise ValueError('console strings overlap the root archive')
        rom = bytearray(ROOT_ARCHIVE+len(archive)); rom[:len(reset)] = reset
        rom[KERNEL:KERNEL+len(body)] = body; rom[STRINGS:STRINGS+len(strings)] = strings
        rom[ROOT_ARCHIVE:] = archive
        digest = hashlib.sha256(rom).hexdigest()
        metadata = {'target':TARGET,'board':'virt-10.0','cpu':'cortex-a53','compiler':version.splitlines()[0],
                    'rustc_commit':re.search(r'^commit-hash: (\S+)',version,re.M)[1],
                    'reset_llvm':f'{major.value}.{minor.value}.{patch.value}',
                    'reset_bytes':len(reset),'initial_sp':STACK_TOP,'reset_disassembly':assembly,
                    'kernel_offset':KERNEL,'kernel_bytes':len(body),'strings_offset':STRINGS,
                    'strings_bytes':len(strings),'root_offset':ROOT_ARCHIVE,'root_bytes':len(archive),'rom_sha256':digest}
        output.mkdir(parents=True,exist_ok=True)
        for filename in ('reset.rust.ll','reset.target.ll','reset.o','kernel.o','kernel.elf','kernel.ll'):
            shutil.copyfile(work/filename,output/filename)
        (output/'rootfs.ustar').write_bytes(archive)
        (output/'resolute-arm64.rom').write_bytes(rom)
        (output/'layout.json').write_text(json.dumps(metadata,indent=2)+'\n')
        print(f'{metadata["compiler"]}, ROM {len(rom)} bytes, SHA-256 {digest}')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out',type=Path,default=ROOT/'build')
    args=parser.parse_args()
    compiler=shutil.which(os.environ.get('RUSTC','rustc'))
    if not compiler:
        parser.error('Install nightly-2026-07-21 and its aarch64-unknown-none-softfloat target, or set RUSTC')
    build(args.out.resolve(),compiler)
