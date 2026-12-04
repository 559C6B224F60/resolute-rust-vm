#!/bin/sh
set -eu
source_dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
out=${1:?Supply an output directory}
mkdir -p "$out"
out=$(CDPATH='' cd -- "$out" && pwd)
llc=${LLC:-llc-22}
export RUSTUP_TOOLCHAIN=nightly-2026-07-21
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
rustc -vV > "$out/toolchain.log"
"$llc" --version | head -4 >> "$out/toolchain.log"
qemu-system-x86_64 --version | head -2 >> "$out/toolchain.log"

rustc --edition 2024 -O "$source_dir/compiler/lower_stack.rs" -o "$tmp/lower-stack"
rustc --edition 2024 -O "$source_dir/compiler/lower_mode.rs" -o "$tmp/lower-mode"
for stage in entry transition protected; do
    bits=16
    if [ "$stage" = protected ]; then bits=32; fi
    cargo rustc --manifest-path "$source_dir/guest/$stage/Cargo.toml" -Zbuild-std=core \
        -Zjson-target-spec --locked --release --target "$source_dir/guest/code$bits.json" \
        --target-dir "$tmp/target" --lib -- --emit=llvm-ir > "$out/$stage-cargo.log" 2>&1
    set -- "$tmp/target/code$bits/release/deps"/resolute_rom_"${stage}"-*.ll
    test "$#" -eq 1
    cp "$1" "$out/$stage.ll"
    "$llc" -O2 -stop-after=finalize-isel "$out/$stage.ll" -o "$out/$stage.mir"
    if [ "$stage" = entry ]; then
        "$tmp/lower-stack" "$out/$stage.mir" "$out/$stage.lowered.mir"
    else
        "$tmp/lower-mode" "$stage" "$out/$stage.mir" "$out/$stage.lowered.mir"
    fi
    "$llc" -O2 -start-after=finalize-isel -verify-machineinstrs -filetype=obj \
        "$out/$stage.lowered.mir" -o "$out/$stage.o"
done

ld -m elf_i386 -T "$source_dir/guest/rom.ld" "$out/entry.o" "$out/transition.o" "$out/protected.o" -o "$out/rom.elf"
readelf -Wr "$out/rom.elf" > "$out/relocations.log"
nm -u "$out/rom.elf" > "$out/undefined-symbols.log"
test ! -s "$out/undefined-symbols.log"
grep -F "There are no relocations" "$out/relocations.log"
nm -n "$out/rom.elf" > "$out/symbols.log"
objdump -h "$out/rom.elf" > "$out/sections.log"
objdump -d -M i8086 -j .reset -j .firmware "$out/rom.elf" > "$out/disassembly-16.log"
objdump -d -j .protected "$out/rom.elf" > "$out/disassembly-32.log"
for section in reset firmware protected; do
    objcopy --only-section=".$section" -O binary "$out/rom.elf" "$out/$section.bin"
done
python3 "$source_dir/guest/verify.py" "$out" > "$out/result.log"
cat "$out/result.log"

python3 - "$out/transition.mir" "$tmp/invalid.mir" <<'PY'
from pathlib import Path
import sys
text = Path(sys.argv[1]).read_text()
old = "8, $noreg, 8 :: (store (s32) into stack + 8)"
assert text.count(old) == 1
Path(sys.argv[2]).write_text(text.replace(old, "8, $noreg, 9 :: (store (s32) into stack + 8)"))
PY
if "$tmp/lower-mode" transition "$tmp/invalid.mir" "$tmp/invalid-out.mir" > "$out/rejection.log" 2>&1; then
    echo "unexpected acceptance of non-zero selector RPL" >&2
    exit 1
fi
test ! -e "$tmp/invalid-out.mir"
grep -F "code selector" "$out/rejection.log"
