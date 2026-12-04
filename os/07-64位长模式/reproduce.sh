#!/bin/sh
set -eu
export LC_ALL=C
source_dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
m04="$source_dir/../04-32位保护模式"
if [ "$#" -lt 1 ] || [ "$#" -gt 2 ] || { [ "$#" -eq 2 ] && [ "$2" != --build-only ] && [ "$2" != --entry-only ]; }; then
    echo "Usage: reproduce.sh OUT [--build-only | --entry-only]" >&2
    exit 2
fi
out=$1
mode=${2:-}
mkdir -p "$out"
out=$(CDPATH='' cd -- "$out" && pwd)
llc=${LLC:-llc-22}
export RUSTUP_TOOLCHAIN=nightly-2026-07-21
export LLC="$llc"
qemu=${QEMU:-qemu-system-x86_64}
export QEMU="$qemu"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM

for tool in rustc cargo "$llc" ld nm readelf objdump objcopy python3; do
    command -v "$tool" > /dev/null || { echo "Missing required tool: $tool" >&2; exit 1; }
done
rustc -vV > "$out/toolchain.log"
"$llc" --version > "$tmp/llvm-version"
head -4 "$tmp/llvm-version" >> "$out/toolchain.log"
required_rust_commit=87e5904f5eb6398af6b22eac2802c78934260c48
grep -qx "commit-hash: $required_rust_commit" "$out/toolchain.log" || { echo "Wrong rustc commit" >&2; exit 1; }
grep -Eq 'LLVM version 22\.1\.8([[:space:]]|$)' "$tmp/llvm-version" || { echo "Expected LLVM 22.1.8" >&2; exit 1; }

if [ -z "$mode" ]; then
    "$qemu" --version > "$tmp/qemu-version"
    head -2 "$tmp/qemu-version" >> "$out/toolchain.log"
fi

predecessor="$m04/evidence"
if [ "${M04_REBUILD:-0}" = 1 ]; then
    predecessor="$out/m04"
    sh "$m04/reproduce.sh" "$predecessor"
else
    (
        cd "$m04"
        grep -E '  (\./)?evidence/(entry|transition)\.o$' SHA256SUMS > "$tmp/predecessor-sums"
        test "$(wc -l < "$tmp/predecessor-sums")" -eq 2
        sha256sum -c "$tmp/predecessor-sums"
    )
fi

rustc --edition 2024 -O "$source_dir/compiler/lower_long.rs" -o "$tmp/lower-long"
for stage in entry32 paging switch32 long; do
    triple=code32
    target="$m04/guest/code32.json"
    if [ "$stage" = long ]; then
        triple=x86_64-unknown-none
        target=$triple
    fi
    cargo rustc --manifest-path "$source_dir/guest/Cargo.toml" -p "resolute-rom-$stage" \
        -Zbuild-std=core -Zjson-target-spec --locked --release --target "$target" \
        --target-dir "$tmp/target" --lib -- -Crelocation-model=static --emit=llvm-ir > "$out/$stage-cargo.log" 2>&1
    set -- "$tmp/target/$triple/release/deps"/resolute_rom_"${stage}"-*.ll
    test "$#" -eq 1
    cp "$1" "$out/$stage.ll"
    "$llc" -O2 -stop-after=finalize-isel "$out/$stage.ll" -o "$out/$stage.mir"
    "$tmp/lower-long" "$stage" "$out/$stage.mir" "$out/$stage.lowered.mir"
    "$llc" -O2 -start-after=finalize-isel -verify-machineinstrs -filetype=obj \
        "$out/$stage.lowered.mir" -o "$out/$stage.o"
    if [ "$mode" = --entry-only ]; then exit 0; fi
done

ld -m elf_i386 -T "$source_dir/guest/rom32.ld" \
    "$predecessor/entry.o" "$predecessor/transition.o" "$out/entry32.o" "$out/paging.o" "$out/switch32.o" -o "$out/rom32.elf"
ld -m elf_x86_64 -T "$source_dir/guest/rom64.ld" "$out/long.o" -o "$out/rom64.elf"
for bits in 32 64; do
    elf="$out/rom$bits.elf"
    readelf -Wr "$elf" > "$out/relocations-$bits.log"
    grep -Fq "There are no relocations" "$out/relocations-$bits.log"
    nm -u "$elf" > "$out/undefined-$bits.log"
    test ! -s "$out/undefined-$bits.log"
    objdump -h "$elf" > "$out/sections-$bits.log"
done
objdump -d -M i8086 -j .reset -j .firmware "$out/rom32.elf" > "$out/disassembly-16.log"
objdump -d -j .protected -j .paging -j .switch "$out/rom32.elf" > "$out/disassembly-32.log"
objdump -d -j .long "$out/rom64.elf" > "$out/disassembly-64.log"
for section in reset firmware protected paging switch; do
    objcopy --only-section=".$section" -O binary "$out/rom32.elf" "$out/$section.bin"
done
objcopy --only-section=.long -O binary "$out/rom64.elf" "$out/long.bin"

# Intentionally invalid build input verifies the compiler shim fails closed.
python3 - "$out/switch32.mir" "$tmp/invalid.mir" <<'PY'
from pathlib import Path
import sys

source, output = map(Path, sys.argv[1:])
mir = source.read_text()
old = "12, $noreg, 24 :: (store (s32) into stack + 12)"
if mir.count(old) != 1:
    raise SystemExit("Expected exactly one fixed selector operand in switch32 MIR")
output.write_text(mir.replace(old, "12, $noreg, 25 :: (store (s32) into stack + 12)"))
PY
if "$tmp/lower-long" switch32 "$tmp/invalid.mir" "$tmp/invalid-out.mir" > "$out/rejection.log" 2>&1; then
    echo "Unexpected acceptance of a changed code selector" >&2
    exit 1
fi
test ! -e "$tmp/invalid-out.mir"
grep -Fq 'unexpected value at stack offset 12' "$out/rejection.log"

if [ "$mode" = --build-only ]; then
    python3 "$source_dir/guest/verify.py" "$out" --pack-only
else
    python3 "$source_dir/guest/verify.py" "$out" > "$out/result.log"
    cat "$out/result.log"
fi
