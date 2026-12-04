#!/usr/bin/env python3
"""SHA-256 deduplicated language-share audit for Resolute root filesystem images."""
import argparse
from collections import defaultdict
from pathlib import Path
import hashlib
import os
import struct
import subprocess
import tempfile
import tarfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "14-Rust核心系统重写/evidence/language-share-v09-vs-v10.txt"


def extract_ext2_from_qcow2(qcow2: Path, out_ext2: Path, tmp: Path):
    raw = tmp / "disk.raw"
    subprocess.run(["qemu-img", "convert", "-f", "qcow2", "-O", "raw", str(qcow2), str(raw)], check=True)
    with raw.open("rb") as f:
        f.seek(1024 + 56)
        whole_disk_ext2 = f.read(2) == b"\x53\xef"
        if not whole_disk_ext2:
            f.seek(1024 + 128 + 32)
            first_lba, last_lba = struct.unpack("<QQ", f.read(16))
    if whole_disk_ext2:
        raw.rename(out_ext2)
        return
    subprocess.run(
        ["dd", f"if={raw}", f"of={out_ext2}", "bs=512", f"skip={first_lba}",
         f"count={last_lba - first_lba + 1}", "conv=sparse", "status=none"],
        check=True,
    )
    raw.unlink(missing_ok=True)


def rust_build_hashes(root: Path) -> set[str]:
    paths = [p / "bin" for p in root.glob("1[24]-*")]
    paths.extend(p / "build" for p in root.glob("13-*"))
    return {
        hashlib.sha256(data).hexdigest()
        for folder in paths if folder.is_dir()
        for path in folder.iterdir()
        if path.is_file() and (data := path.read_bytes()).startswith(b"\x7fELF")
    }


def ubuntu_build_hashes(base: Path) -> tuple[set[str], set[str]]:
    originals: set[str] = set()
    uutils: set[str] = set()
    with tarfile.open(base, "r:*") as archive:
        for file in archive:
            if not file.isfile():
                continue
            stream = archive.extractfile(file)
            if stream is None or stream.read(4) != b"\x7fELF":
                continue
            digest = hashlib.sha256(b"\x7fELF" + stream.read()).hexdigest()
            path = file.name.removeprefix("./")
            (uutils if path == "usr/bin/coreutils" or path.startswith("usr/lib/cargo/bin/coreutils/") else originals).add(digest)
    return originals, uutils


def is_rust_elf(data: bytes, digest: str, rust: set[str], stock: set[str]) -> bool:
    if digest in stock:
        return False
    if digest in rust:
        return True
    return any(marker in data for marker in (
        b"rust_eh_personality", b"/rustc/", b"library/core/src/",
        b"library/alloc/src/", b"library/std/src/", b"_RNv", b"rustc version ",
    ))


def audit_ext2(label: str, ext2: Path, rust: set[str], stock: set[str]) -> str:
    with tempfile.TemporaryDirectory() as tmp:
        t = Path(tmp)
        tree = t / "tree"
        tree.mkdir()
        subprocess.run(["debugfs", "-R", f"rdump / {tree}", str(ext2)], check=True, capture_output=True)

        seen_hashes: dict[str, tuple[str, int, str]] = {}
        path_counts: dict[str, int] = defaultdict(int)
        for p in sorted(tree.rglob("*")):
            if p.is_symlink() or not p.is_file():
                continue
            rel = "/" + str(p.relative_to(tree))
            data = p.read_bytes()
            h = hashlib.sha256(data).hexdigest()
            sz = len(data)
            if data[:4] == b"\x7fELF":
                is_so = ".so" in p.name or rel.startswith("/usr/lib/") and ".so" in rel.split("/")[-1]
                # Executables inside /usr/lib/cargo/bin/coreutils/ are binaries, not .so
                if "/cargo/bin/" in rel:
                    is_so = False
                if is_rust_elf(data, h, rust, stock):
                    cat = "rust_so" if is_so else "rust_elf"
                elif is_so:
                    cat = "non_rust_so"
                else:
                    cat = "non_rust_bin"
            elif data[:2] == b"#!":
                cat = "script"
            else:
                cat = "data_other"
            path_counts[cat] += 1
            if h not in seen_hashes:
                seen_hashes[h] = (cat, sz, rel)

        uniq_cnt: dict[str, int] = defaultdict(int)
        uniq_bytes: dict[str, int] = defaultdict(int)
        for cat, sz, _ in seen_hashes.values():
            uniq_cnt[cat] += 1
            uniq_bytes[cat] += sz

        rust_b = uniq_bytes["rust_elf"]
        non_bin_b = uniq_bytes["non_rust_bin"]
        non_so_b = uniq_bytes["non_rust_so"]
        rust_so_b = uniq_bytes["rust_so"]
        total_elf_b = rust_b + rust_so_b + non_bin_b + non_so_b
        total_exe_b = rust_b + non_bin_b
        elf_share = ((rust_b + rust_so_b) / total_elf_b * 100.0) if total_elf_b else 0.0
        exe_share = (rust_b / total_exe_b * 100.0) if total_exe_b else 0.0

        lines = [f"=== {label} ==="]
        for cat in ("rust_elf", "rust_so", "non_rust_bin", "non_rust_so", "script", "data_other"):
            mib = uniq_bytes[cat] / (1024 * 1024)
            lines.append(
                f"  {cat:<14}: {uniq_cnt[cat]:4d} unique ({path_counts[cat]:4d} paths), "
                f"{mib:6.2f} MiB ({uniq_bytes[cat]:10d} B)"
            )
        lines.append(
            f"  Unique ELF Rust share (all ELFs incl .so) : {elf_share:6.2f}% "
            f"({(rust_b + rust_so_b) / (1024*1024):.2f} / {total_elf_b / (1024*1024):.2f} MiB)"
        )
        lines.append(
            f"  Unique Executable Rust share (excl .so)   : {exe_share:6.2f}% "
            f"({rust_b / (1024*1024):.2f} / {total_exe_b / (1024*1024):.2f} MiB)"
        )
        return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ubuntu-base", type=Path, action="append", default=[])
    parser.add_argument("--image", action="append", default=[], metavar="LABEL=PATH",
                        help="append a qcow2 or ext2 image to the historical comparison")
    parser.add_argument("--rust-hashes", type=Path, action="append", default=[],
                        help="SHA-256 manifest generated from the corresponding Rust build")
    parser.add_argument("--output", type=Path, default=OUT.with_name("language-share-provenance.txt"))
    args = parser.parse_args()
    rust = rust_build_hashes(ROOT)
    stock = set()
    for archive in args.ubuntu_base:
        original, uutils = ubuntu_build_hashes(archive)
        stock.update(original)
        rust.update(uutils)
    for manifest in args.rust_hashes:
        for line in manifest.read_text().splitlines():
            digest, _, _ = line.partition(" ")
            if len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest):
                parser.error(f"invalid SHA-256 entry in {manifest}")
            rust.add(digest)
    reports = ["Byte-weighted unique ELF share. Rust attribution uses build hashes or Rust compiler markers."]
    with tempfile.TemporaryDirectory() as tmp:
        t = Path(tmp)
        targets = [
            ("resolute-v09-x86_64", ROOT / "resolute-v09-x86_64/resolute-rust.qcow2", True),
            ("resolute-v10-x86_64", ROOT / "resolute-v10-x86_64/resolute-rust.qcow2", True),
            ("resolute-pure-rust-x86_64", ROOT / "resolute-pure-rust-x86_64/resolute-pure-rust.qcow2", True),
            ("resolute-v10-arm64", ROOT / "resolute-v10-arm64/rootfs.ext2", False),
        ]
        for argument in args.image:
            label, sep, filename = argument.partition("=")
            path = Path(filename)
            if not sep or not label or not path.is_file() or path.suffix not in (".qcow2", ".ext2"):
                parser.error(f"expected LABEL=PATH to a qcow2 or ext2 image: {argument}")
            targets.append((label, path, path.suffix == ".qcow2"))
        for label, path, is_qcow2 in targets:
            if not path.exists():
                reports.append(f"=== {label} ===\n  (skipped: {path} not present)")
                continue
            if is_qcow2:
                ext2 = t / "root.ext2"
                extract_ext2_from_qcow2(path, ext2, t)
                reports.append(audit_ext2(label, ext2, rust, stock))
                ext2.unlink(missing_ok=True)
            else:
                reports.append(audit_ext2(label, path, rust, stock))

    text = "\n\n".join(reports) + "\n"
    args.output.write_text(text)
    print(text)


if __name__ == "__main__":
    main()
