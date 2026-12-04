#!/usr/bin/env python3
"""SHA-256 deduplicated language-share audit for Resolute root filesystem images."""
import argparse
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
import hashlib
import re
import struct
import subprocess
import tempfile
import tarfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "14-Rust核心系统重写/evidence/language-share-v09-vs-v10.txt"
SHARED_NAME = re.compile(r"\.so(?:\.|$)")
RUST_MARKERS = re.compile(
    rb"\x00rust_eh_personality\x00|rustc version \d+\.\d+|"
    rb"/rustc/[0-9a-f]{40}/|library/(?:core|alloc|std)/src/"
)


@dataclass(frozen=True)
class Totals:
    rust_exec: int
    non_rust_exec: int
    rust_shared: int
    non_rust_shared: int
    non_rust_shared_count: int

    @property
    def executable_share(self):
        return self.rust_exec / max(1, self.rust_exec + self.non_rust_exec) * 100

    @property
    def elf_share(self):
        rust = self.rust_exec + self.rust_shared
        return rust / max(1, rust + self.non_rust_exec + self.non_rust_shared) * 100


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
    return RUST_MARKERS.search(data) is not None


def audit_ext2(label: str, ext2: Path, rust: set[str], stock: set[str]) -> tuple[str, Totals]:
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
            data = p.read_bytes()
            h = hashlib.sha256(data).hexdigest()
            sz = len(data)
            if data[:4] == b"\x7fELF":
                # Both shipped architectures use little-endian ELF64.
                kind = struct.unpack_from("<H", data, 16)[0]
                is_so = kind == 3 and SHARED_NAME.search(p.name) is not None
                is_executable = bool(p.stat().st_mode & 0o111) and kind in (2, 3)
                if not (is_so or is_executable):
                    cat = "other_elf"
                elif is_rust_elf(data, h, rust, stock):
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
                seen_hashes[h] = (cat, sz)

        uniq_cnt: dict[str, int] = defaultdict(int)
        uniq_bytes: dict[str, int] = defaultdict(int)
        for cat, sz in seen_hashes.values():
            uniq_cnt[cat] += 1
            uniq_bytes[cat] += sz

        totals = Totals(uniq_bytes["rust_elf"], uniq_bytes["non_rust_bin"], uniq_bytes["rust_so"],
                        uniq_bytes["non_rust_so"], uniq_cnt["non_rust_so"])

        lines = [f"=== {label} ==="]
        for cat in ("rust_elf", "rust_so", "non_rust_bin", "non_rust_so", "other_elf", "script", "data_other"):
            mib = uniq_bytes[cat] / (1024 * 1024)
            lines.append(
                f"  {cat:<14}: {uniq_cnt[cat]:4d} unique ({path_counts[cat]:4d} paths), "
                f"{mib:6.2f} MiB ({uniq_bytes[cat]:10d} B)"
            )
        lines.append(f"  Unique loadable ELF Rust share (incl. .so): {totals.elf_share:6.2f}%")
        lines.append(f"  Unique executable ELF Rust share:         {totals.executable_share:6.2f}%")
        return "\n".join(lines), totals


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ubuntu-base", type=Path, action="append", default=[])
    parser.add_argument("--image", action="append", default=[], metavar="LABEL=PATH",
                        help="audit the specified qcow2 or ext2 images")
    parser.add_argument("--rust-hashes", type=Path, action="append", default=[],
                        help="SHA-256 manifest generated from the corresponding Rust build")
    parser.add_argument("--output", type=Path, default=OUT.with_name("language-share-provenance.txt"))
    parser.add_argument("--require-final-targets", action="store_true",
                        help="fail unless both Ubuntu images meet the thresholds and both pure images are 100%% Rust")
    args = parser.parse_args()
    rust = set() if args.rust_hashes else rust_build_hashes(ROOT)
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
    measured = {}
    with tempfile.TemporaryDirectory() as tmp:
        t = Path(tmp)
        targets = [] if args.image else [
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
            else:
                ext2 = path
            if label in measured:
                parser.error(f"duplicate image label: {label}")
            report, totals = audit_ext2(label, ext2, rust, stock)
            measured[label] = totals
            reports.append(report)
            if is_qcow2:
                ext2.unlink()

    summary = ["| Image | Rust executable ELF bytes | Rust loadable ELF bytes | Non-Rust .so |",
               "| --- | ---: | ---: | ---: |"]
    for label, totals in measured.items():
        summary.append(f"| {label} | {totals.executable_share:.2f}% | {totals.elf_share:.2f}% | "
                       f"{totals.non_rust_shared_count} |")
    reports.append("\n".join(summary))
    failed = []
    if args.require_final_targets:
        for arch in ("x86_64", "arm64"):
            for variant in ("ubuntu", "pure-rust"):
                label = f"resolute-{variant}-{arch}"
                totals = measured.get(label)
                if totals is None or totals.rust_exec == 0:
                    failed.append(f"{label}: missing image or Rust executables")
                elif variant == "pure-rust":
                    if totals.non_rust_exec or totals.non_rust_shared:
                        failed.append(f"{label}: expected 100% Rust executable ELF and shared libraries")
                elif (totals.rust_exec < 4 * totals.non_rust_exec
                        or totals.non_rust_shared_count >= 50):
                    failed.append(f"{label}: requires >=80% Rust executable ELF bytes and <50 non-Rust .so files")
    if failed:
        reports.append("\n".join(["Final language-share gate FAILED", *failed]))
    text = "\n\n".join(reports) + "\n"
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(text)
    print(text)
    if failed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
