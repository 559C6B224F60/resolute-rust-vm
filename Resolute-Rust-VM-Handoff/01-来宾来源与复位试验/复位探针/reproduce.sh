#!/bin/sh
set -eu
probe=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
out=${1:?Supply an output directory}
mkdir -p "$out"
out=$(CDPATH='' cd -- "$out" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$probe"
export RUSTUP_TOOLCHAIN=nightly-2026-07-21
rustc -vV > "$out/compiler.txt"
qemu-system-x86_64 --version > "$out/qemu.txt"
cargo rustc -Zbuild-std=core -Zjson-target-spec --locked --release --target target.json \
    --target-dir "$tmp/target" --lib -- --emit=obj > "$out/cargo.log" 2>&1
set -- "$tmp/target/target/release/deps"/reset_probe-*.o
test "$#" -eq 1
obj="$1"
readelf -r "$obj" > "$out/reset-rust.relocations"
objcopy -O binary --only-section=.reset "$obj" "$tmp/reset-rust.bin"
as --32 control.S -o "$tmp/control.o"
objcopy -O binary --only-section=.reset "$tmp/control.o" "$tmp/reset-control.bin"
objdump -d -M i8086 "$obj" > "$out/reset-rust.disasm"
objdump -d -M i8086 "$tmp/control.o" > "$out/reset-control.disasm"
python3 run_reset.py rust "$tmp/reset-rust.bin" "$out" > "$out/reset-results.log"
python3 run_reset.py control "$tmp/reset-control.bin" "$out" >> "$out/reset-results.log"
cat "$out/reset-results.log"
