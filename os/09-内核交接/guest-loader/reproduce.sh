#!/bin/sh
set -eu
export LC_ALL=C
loader=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
root="$loader/../.."
m04="$root/04-32位保护模式"
m05="$root/07-64位长模式"
if [ "$#" -lt 1 ] || [ "$#" -gt 2 ] || { [ "$#" -eq 2 ] && [ "$2" != --build-only ]; }; then
    echo "Usage: reproduce.sh OUT [--build-only]" >&2
    exit 2
fi
out=$1
mode=${2:-}
mkdir -p "$out"
out=$(CDPATH='' cd -- "$out" && pwd)
export RUSTUP_TOOLCHAIN=nightly-2026-07-21
llc=${LLC:-llc-22}
export LLC="$llc"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM

M04_REBUILD=0 sh "$m05/reproduce.sh" "$tmp/m05" --entry-only > "$out/m05-build.log"
cp "$tmp/m05/toolchain.log" "$out/toolchain.log"
rustc --edition 2024 -O "$m05/compiler/lower_long.rs" -o "$tmp/lower-long"

target="$m04/guest/code32.json"
cargo rustc --manifest-path "$loader/Cargo.toml" -Zbuild-std=core \
    -Zbuild-std-features=compiler-builtins-mem -Zjson-target-spec \
    --locked --release --target "$target" --target-dir "$tmp/loader" --lib \
    -- -Crelocation-model=static > "$out/loader-cargo.log" 2>&1
archive="$tmp/loader/code32/release/libresolute_guest_loader.a"

for mode_abi in kick enter fail pci; do
    cargo rustc --manifest-path "$loader/abi/Cargo.toml" -Zbuild-std=core \
        -Zjson-target-spec --locked --release --features "$mode_abi" --target "$target" \
        --target-dir "$tmp/abi" --lib -- -Crelocation-model=static --emit=llvm-ir \
        > "$out/$mode_abi-cargo.log" 2>&1
    set -- "$tmp/abi/code32/release/deps"/resolute_loader_abi-*.ll
    test "$#" -eq 1
    mv "$1" "$out/$mode_abi.ll"
    "$llc" -O2 -stop-after=finalize-isel "$out/$mode_abi.ll" -o "$out/$mode_abi.mir"
    "$tmp/lower-long" "$mode_abi" "$out/$mode_abi.mir" "$out/$mode_abi.lowered.mir"
    "$llc" -O2 -start-after=finalize-isel -verify-machineinstrs -filetype=obj \
        "$out/$mode_abi.lowered.mir" -o "$out/$mode_abi.o"
done

ld -m elf_i386 --gc-sections --undefined=load_kernel -T "$loader/rom.ld" \
    "$m04/evidence/entry.o" "$m04/evidence/transition.o" "$tmp/m05/entry32.o" \
    "$archive" "$out/kick.o" "$out/enter.o" "$out/fail.o" "$out/pci.o" -o "$out/rom.elf"
readelf -Wr "$out/rom.elf" > "$out/relocations.log"
nm -u "$out/rom.elf" > "$out/undefined.log"
objdump -h "$out/rom.elf" > "$out/sections.log"
test ! -s "$out/undefined.log"
grep -Fq "There are no relocations" "$out/relocations.log"
objdump -d -j .loader "$out/rom.elf" > "$out/disassembly.log"
objdump -d --no-show-raw-insn --disassemble=enter_kernel "$out/rom.elf" > "$out/handoff-disassembly.log"
for section in firmware protected loader reset; do
    objcopy --only-section=".$section" -O binary "$out/rom.elf" "$out/$section.bin"
done

if [ "$mode" = --build-only ]; then
    python3 "$loader/verify_loader.py" "$out" --pack-only
else
    unzip -p "$root/Resolute-Rust-VM-0.7.zip" resolute-kernel > "$out/kernel.flat"
    python3 "$loader/verify_loader.py" "$out" > "$out/result.log"
    cat "$out/result.log"
fi
