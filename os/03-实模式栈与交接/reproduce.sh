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

rustc --edition 2024 -O "$source_dir/compiler/lower_stack.rs" -o "$tmp/lower-entry"
rustc --edition 2024 -O "$source_dir/compiler/lower_port_io.rs" -o "$tmp/lower-main"
for name in entry main; do
    cargo rustc --manifest-path "$source_dir/guest/$name/Cargo.toml" -Zbuild-std=core \
        -Zjson-target-spec --locked --release --target "$source_dir/guest/target.json" \
        --target-dir "$tmp/target" --lib -- --emit=llvm-ir > "$out/$name-cargo.log" 2>&1
    set -- "$tmp/target/target/release/deps"/resolute_rom_"${name}"-*.ll
    test "$#" -eq 1
    cp "$1" "$out/$name.ll"
    "$llc" -O2 -stop-after=finalize-isel "$out/$name.ll" -o "$out/$name.mir"
    "$tmp/lower-$name" "$out/$name.mir" "$out/$name.lowered.mir"
    "$llc" -O2 -start-after=finalize-isel -verify-machineinstrs -filetype=obj \
        "$out/$name.lowered.mir" -o "$out/$name.o"
done
readelf -Wr "$out/entry.o" > "$out/entry-relocations.log"
grep -E 'R_386_PC32.*firmware_main' "$out/entry-relocations.log"
ld -m elf_i386 -T "$source_dir/guest/rom.ld" "$out/entry.o" "$out/main.o" -o "$out/rom.elf"
readelf -Wr "$out/rom.elf" > "$out/linked-relocations.log"
nm -u "$out/rom.elf" > "$out/undefined-symbols.log"
test ! -s "$out/undefined-symbols.log"
grep -F "There are no relocations" "$out/linked-relocations.log"
objdump -d -M i8086 "$out/rom.elf" > "$out/disassembly.log"
nm -n "$out/rom.elf" > "$out/layout.log"
objcopy --only-section=.reset -O binary "$out/rom.elf" "$out/reset.bin"
objcopy --only-section=.firmware -O binary "$out/rom.elf" "$out/firmware.bin"
python3 "$source_dir/guest/verify_handoff.py" "$out/reset.bin" "$out/firmware.bin" "$out" > "$out/serial.log"
cat "$out/serial.log"

python3 - "$out/entry.mir" "$tmp/unaligned.mir" <<'PY'
from pathlib import Path
import sys
text = Path(sys.argv[1]).read_text()
old = "28672 :: (store (s32) into stack)"
assert text.count(old) == 1
Path(sys.argv[2]).write_text(text.replace(old, "28676 :: (store (s32) into stack)"))
PY
if "$tmp/lower-entry" "$tmp/unaligned.mir" "$tmp/unaligned-out.mir" > "$out/rejection.log" 2>&1; then
    echo "unexpected acceptance of misaligned stack top" >&2
    exit 1
fi
test ! -e "$tmp/unaligned-out.mir"
grep -F "expected a 16-byte aligned real-mode stack top" "$out/rejection.log"
