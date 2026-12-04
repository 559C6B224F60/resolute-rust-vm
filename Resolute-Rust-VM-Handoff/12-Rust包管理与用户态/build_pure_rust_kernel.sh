#!/usr/bin/env bash
set -euo pipefail
umask 022
export LC_ALL=C
export PATH="/opt/cargo/bin:$PATH"
export RUSTUP_HOME="${RUSTUP_HOME:-/opt/rustup}"
export CARGO_HOME="${CARGO_HOME:-/opt/cargo}"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-nightly-2026-07-21}"
export RESOLUTE_TERMINAL_KERNEL=1
export CARGO_PROFILE_RELEASE_OPT_LEVEL="${CARGO_PROFILE_RELEASE_OPT_LEVEL:-z}"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-1}"

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
K=$ROOT/"11-深层内核与超轻量x86"
if [[ "${1:-}" == --stage || "${1:-}" == --compat-stage ]]; then
    STAGE=${2:?usage: build_pure_rust_kernel.sh --stage NEW_DIRECTORY}
    mkdir -- "$STAGE"
else
    OUT=${1:-"$ROOT/resolute-pure-rust-x86_64"}
    test -s "$OUT/resolute-pure-rust.qcow2"
fi
TMP=$(mktemp -d)
trap 'rm -rf -- "$TMP"' EXIT
mkdir -p "$TMP/build/asterinas" "$TMP/build/deps/linux_vdso"

SRC="$TMP/src"
echo "=== 1. Unpack frozen sources, rebuild the Rust vDSO and apply the x86 patch stack ==="
sh "$K/prepare_x86_source.sh" "$SRC"
tar xf "$SRC/kernel/asterinas-0.19.0.tar.gz" -C "$TMP/build/asterinas" --strip-components=1
for dep in smoltcp inherit-methods-macro; do
    mkdir -p "$TMP/build/deps/$dep"
    tar xf "$SRC/kernel/deps/$dep.tgz" -C "$TMP/build/deps/$dep" --strip-components=1
done
patch --batch -d "$TMP/build/deps/smoltcp" -p1 < "$SRC/kernel/deps/smoltcp-docs.patch"
export VDSO_LIBRARY_DIR="$TMP/build/deps/linux_vdso"
(cd "$SRC" && sh kernel/vdso/build.sh "$VDSO_LIBRARY_DIR")

for change in "$SRC"/kernel/*.patch; do
    patch --batch -d "$TMP/build/asterinas" -p1 < "$change"
done
python3 "$SRC/kernel/configure.py" "$TMP/build/asterinas"

if [[ "${1:-}" != --compat-stage ]]; then
echo "=== 2. Relocate KERNEL_LMA=0x200000 (2 MiB) for 16 MiB pure-Rust guest ==="
python3 - "$TMP/build/asterinas/resolute-boot/multiboot2.ld" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
s = p.read_text()
assert "KERNEL_LMA = 0x1000000;" in s and "BSP_BOOT_LMA = 0x1001000;" in s
s = s.replace("KERNEL_LMA = 0x1000000;", "KERNEL_LMA = 0x200000;")
s = s.replace("BSP_BOOT_LMA = 0x1001000;", "BSP_BOOT_LMA = 0x201000;")
p.write_text(s)
PY
fi

echo "=== 3. Build micro-kernel ==="
(cd "$TMP/build/asterinas" && "$SRC/kernel/build.sh")

objcopy --strip-debug "$TMP/build/asterinas/target/x86_64-unknown-none/release/resolute-boot" "$TMP/kernel.elf"
python3 "$SRC/tools/direct-kernel.py" "$TMP/kernel.elf" "$TMP/resolute-kernel"
objcopy --strip-all "$TMP/kernel.elf"
sh "$SRC/tools/build-uefi.sh" "$TMP"
if [[ -n "${STAGE:-}" ]]; then
    cp "$TMP/kernel.elf" "$TMP/resolute-kernel" "$TMP/BOOTX64.EFI" "$K/bios.bin" "$STAGE/"
    cp -R "$SRC/firmware" "$STAGE/firmware"
    cp "$TMP/BOOTX64.EFI" "$STAGE/firmware/BOOTX64.EFI"
    exit 0
fi

echo "=== 4. Update ESP /kernel in resolute-pure-rust.qcow2 ==="
qemu-img convert -f qcow2 -O raw "$OUT/resolute-pure-rust.qcow2" "$TMP/disk.raw"
python3 - "$TMP/disk.raw" "$TMP/kernel.elf" "$TMP/BOOTX64.EFI" "$TMP/efi.fat" <<'PY'
import subprocess, struct, sys
from pathlib import Path
raw, kelf, efi_bin, efi_fat = map(Path, sys.argv[1:])
with raw.open("rb") as f:
    f.seek(1024 + 32)
    p1_first, p1_last = struct.unpack("<QQ", f.read(16))
    f.seek(1024 + 128 + 32)
    p2_first, p2_last = struct.unpack("<QQ", f.read(16))
assert p1_first == 2048 and p1_last - p1_first + 1 == 131072
subprocess.run(["truncate", "-s", "64M", str(efi_fat)], check=True)
subprocess.run(["mformat", "-i", str(efi_fat), "-F", "-v", "RESOLUTE", "::"], check=True)
subprocess.run(["mmd", "-i", str(efi_fat), "::/EFI", "::/EFI/BOOT"], check=True)
subprocess.run(["mcopy", "-i", str(efi_fat), str(efi_bin), "::/EFI/BOOT/BOOTX64.EFI"], check=True)
subprocess.run(["mcopy", "-i", str(efi_fat), str(kelf), "::/kernel"], check=True)
subprocess.run(["dd", f"if={efi_fat}", f"of={raw}", "bs=4M", "oflag=seek_bytes",
                f"seek={p1_first * 512}", "conv=notrunc", "status=none"], check=True)
PY
qemu-img convert -c -f raw -O qcow2 "$TMP/disk.raw" "$TMP/new.qcow2"
qemu-img check -q "$TMP/new.qcow2"
cp "$TMP/new.qcow2" "$OUT/resolute-pure-rust.qcow2"

cp "$TMP/resolute-kernel" "$TMP/BOOTX64.EFI" "$OUT/"
cp "$TMP/BOOTX64.EFI" "$OUT/firmware/BOOTX64.EFI"
ls -lh "$OUT/"
echo "MICRO-KERNEL (0x200000) BUILT AND INTEGRATED"
