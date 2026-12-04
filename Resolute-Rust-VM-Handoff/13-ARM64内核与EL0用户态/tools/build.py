#!/usr/bin/env python3
"""Cross-compile the ARM64 EL1->EL0 kernel ROM (reset.rs via LLVM + kernel.rs via rustc/rust-lld)."""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tempfile
from zipfile import ZipFile

from llvm_build import LLVM, lower_reset, section_text

ROOT = Path(__file__).resolve().parents[1]
TARGET = "aarch64-unknown-none-softfloat"
KERNEL = 0x1000
STACK_BOTTOM = 0x403f9000
STACK_TOP = 0x40400000


def extract_kernel(path: Path) -> bytes:
    data = path.read_bytes()
    if data[:7] != b"\x7fELF\x02\x01\x01" or struct.unpack_from("<HH", data, 16) != (2, 183):
        raise ValueError("expected AArch64 ELF executable")
    entry, offset = struct.unpack_from("<QQ", data, 24)
    step, count = struct.unpack_from("<HH", data, 54)
    if entry != KERNEL or step != 56:
        raise ValueError(f"unexpected kernel ELF entry {entry:#x}")
    headers = [struct.unpack_from("<IIQQQQQQ", data, offset + i * step) for i in range(count)]
    rom_segs = [h for h in headers if h[0] == 1 and h[5] > 0]
    if len(rom_segs) != 1:
        raise ValueError(f"expected 1 non-empty ROM PT_LOAD segment, got {len(rom_segs)}")
    _, flags, source, virt, phys, filesz, memsz, _ = rom_segs[0]
    if (flags, virt, phys) != (5, KERNEL, KERNEL) or filesz != memsz or source + filesz > len(data):
        raise ValueError("unexpected ROM PT_LOAD layout")
    return data[source:source + filesz]


def check_reset(assembly: list[str]):
    if len(assembly) != 4:
        raise ValueError(f"unexpected reset shape {assembly}")
    for index, expected in ((0, STACK_TOP), (2, KERNEL)):
        move = re.fullmatch(r"mov w(\d+), #(0x[0-9a-f]+|\d+)", assembly[index])
        if not move or int(move[2], 0) != expected:
            raise ValueError(f"reset instruction mismatch at {index}: {assembly[index]}")
        consumer = ("mov sp, x" if index == 0 else "br x") + move[1]
        if assembly[index + 1] != consumer:
            raise ValueError(f"reset register mismatch at {index + 1}: {assembly[index + 1]}")


def build(output: Path, rustc: str):
    version = subprocess.check_output([rustc, "-vV"], text=True)
    sysroot = Path(subprocess.check_output([rustc, "--print", "sysroot"], text=True).strip())
    candidates = sorted((sysroot / "lib").glob("libLLVM.so.*-rust-*"))
    library = os.environ.get("RESOLUTE_LLVM") or (str(candidates[0]) if candidates else None)
    llvm = LLVM(library)
    major, minor, patch = (ctypes.c_uint() for _ in range(3))
    llvm.lib.LLVMGetVersion(ctypes.byref(major), ctypes.byref(minor), ctypes.byref(patch))

    with tempfile.TemporaryDirectory(prefix="resolute-arm64-v02-") as td:
        work = Path(td)
        common = [
            "--crate-type=lib", "--edition=2024", "--target", TARGET,
            "-Copt-level=s", "-Cpanic=abort", "-Ccodegen-units=1",
            "-Coverflow-checks=no", "-Crelocation-model=static",
            "--remap-path-prefix", str(ROOT) + "=/resolute",
            "--remap-path-prefix", str(work) + "=/build",
        ]
        source_ir = work / "reset.rust.ll"
        reset_obj = work / "reset.o"
        subprocess.run([rustc, ROOT / "src/reset.rs", *common, f"--emit=llvm-ir={source_ir}"], check=True)
        reset_ir = lower_reset(source_ir.read_text(), STACK_BOTTOM, KERNEL)
        (work / "reset.target.ll").write_text(reset_ir)
        llvm.emit(reset_ir, reset_obj)
        reset = section_text(reset_obj, "reset")
        assembly = llvm.disassemble(reset)
        check_reset(assembly)

        shutil.copyfile(ROOT / "tools/kernel.Cargo.toml", work / "Cargo.toml")
        shutil.copyfile(ROOT / "tools/kernel.Cargo.lock", work / "Cargo.lock")
        (work / "src").symlink_to(ROOT / "src", target_is_directory=True)
        (work / "smoltcp").mkdir()
        with ZipFile(ROOT.parent / "Resolute-Rust-VM-0.7.zip") as frozen:
            archive = work / "smoltcp.tgz"
            archive.write_bytes(frozen.read("kernel/deps/smoltcp.tgz"))
        subprocess.run([
            "tar", "-xzf", archive, "-C", work / "smoltcp", "--strip-components=1",
        ], check=True)
        options = [
            f"-Clink-arg=-T{ROOT / 'tools/kernel.ld'}",
            "-Clink-arg=--gc-sections", "-Clink-arg=--no-undefined",
            "-Clink-arg=--build-id=none", "-Crelocation-model=static",
            f"--remap-path-prefix={ROOT}=/resolute",
            f"--remap-path-prefix={work}=/build",
        ]
        env = {**os.environ, "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(options), "RUSTC": rustc}
        target = work / "target"
        subprocess.run([
            "cargo", "build", "--offline", "--locked", "--release", "--target", TARGET,
            "--target-dir", target,
        ], cwd=work, env=env, check=True)
        elf = target / TARGET / "release" / "resolute-arm64-kernel"
        body = extract_kernel(elf)
        if len(reset) > KERNEL:
            raise ValueError("reset stub overlaps kernel offset 0x1000")

        rom = bytearray(KERNEL + len(body))
        rom[:len(reset)] = reset
        rom[KERNEL:KERNEL + len(body)] = body
        digest = hashlib.sha256(rom).hexdigest()

        output.mkdir(parents=True, exist_ok=True)
        rom_path = output / "resolute-arm64-v02.rom"
        rom_path.write_bytes(rom)
        shutil.copyfile(elf, output / "kernel.elf")
        meta = {
            "target": TARGET,
            "board": "virt-10.0,gic-version=2,secure=off,virtualization=off",
            "cpu": "cortex-a53",
            "compiler": version.splitlines()[0],
            "reset_llvm": f"{major.value}.{minor.value}.{patch.value}",
            "reset_bytes": len(reset),
            "reset_disassembly": assembly,
            "kernel_offset": KERNEL,
            "kernel_bytes": len(body),
            "rom_bytes": len(rom),
            "rom_sha256": digest,
        }
        (output / "layout.json").write_text(json.dumps(meta, indent=2) + "\n")
        print(f"ARM64 ROM built: {rom_path} ({len(rom)} bytes, kernel {len(body)} bytes, sha256 {digest})")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--out", type=Path, default=ROOT / "build")
    args = p.parse_args()
    rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
    if not rustc:
        p.error("Missing rustc in PATH")
    build(args.out.resolve(), rustc)
