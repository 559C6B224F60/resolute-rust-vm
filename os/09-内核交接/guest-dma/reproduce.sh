#!/bin/sh
set -eu
export LC_ALL=C
probe=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
root="$probe/../.."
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
llc=${LLC:-llc-22}
export LLC="$llc"
export RUSTUP_TOOLCHAIN=nightly-2026-07-21
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM

# Build the same verified 32-bit entry object used by the M05 startup path.
# Reuse the two original, separately verified M04 objects for the earlier modes.
M04_REBUILD=0 sh "$m05/reproduce.sh" "$tmp/m05" --entry-only > "$out/m05-build.log"
cp "$tmp/m05/toolchain.log" "$out/toolchain.log"
rustc --edition 2024 -O "$m05/compiler/lower_long.rs" -o "$tmp/lower-long"

for variant in signature wrong-key; do
    result="$out/$variant"
    mkdir -p "$result"
    set --
    if [ "$variant" = wrong-key ]; then set -- --features wrong-key; fi
    cargo rustc --manifest-path "$probe/Cargo.toml" -Zbuild-std=core -Zjson-target-spec \
        --locked --release --target "$m04/guest/code32.json" --target-dir "$tmp/$variant" \
        "$@" --lib -- -Crelocation-model=static --emit=llvm-ir > "$result/cargo.log" 2>&1
    set -- "$tmp/$variant/code32/release/deps"/resolute_dma_probe-*.ll
    test "$#" -eq 1
    cp "$1" "$result/probe.ll"
    "$llc" -O2 -stop-after=finalize-isel "$result/probe.ll" -o "$result/probe.mir"
    "$tmp/lower-long" dma-probe "$result/probe.mir" "$result/probe.lowered.mir"
    "$llc" -O2 -start-after=finalize-isel -verify-machineinstrs -filetype=obj \
        "$result/probe.lowered.mir" -o "$result/probe.o"

    ld -m elf_i386 -T "$probe/rom.ld" "$m04/evidence/entry.o" "$m04/evidence/transition.o" \
        "$tmp/m05/entry32.o" "$result/probe.o" -o "$result/rom.elf"
    readelf -Wr "$result/rom.elf" > "$result/relocations.log"
    nm -u "$result/rom.elf" > "$result/undefined.log"
    objdump -h "$result/rom.elf" > "$result/sections.log"
    test ! -s "$result/undefined.log"
    grep -Fq "There are no relocations" "$result/relocations.log"
    objdump -d -j .dma "$result/rom.elf" > "$result/disassembly.log"
    for section in firmware protected dma reset; do
        objcopy --only-section=".$section" -O binary "$result/rom.elf" "$result/$section.bin"
    done

    python3 "$probe/verify_dma.py" "$result" "$variant" --pack-only
    if [ "$mode" != --build-only ]; then
        python3 "$probe/verify_dma.py" "$result" "$variant" > "$result/result.log"
        cat "$result/result.log"
    fi
done
