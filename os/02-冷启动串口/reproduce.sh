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
rustc --edition 2024 -O "$source_dir/compiler/lower_port_io.rs" -o "$tmp/lower-port-io"

build_probe() {
    name=$1
    port=$2
    byte=$3
    shift 3
    mkdir -p "$out/$name"
    result="$out/$name"
    rm -f "$tmp/target/target/release/deps"/reset_probe-*.ll
    cargo rustc --manifest-path "$source_dir/guest/Cargo.toml" -Zbuild-std=core \
        -Zjson-target-spec --locked --release --target "$source_dir/guest/target.json" \
        --target-dir "$tmp/target" --lib "$@" -- --emit=llvm-ir > "$result/cargo.log" 2>&1
    set -- "$tmp/target/target/release/deps"/reset_probe-*.ll
    test "$#" -eq 1
    cp "$1" "$result/reset.ll"
    "$llc" -O2 -stop-after=finalize-isel "$result/reset.ll" -o "$result/before.mir"
    "$tmp/lower-port-io" "$result/before.mir" "$result/lowered.mir"
    "$llc" -O2 -start-after=finalize-isel -verify-machineinstrs -filetype=obj \
        "$result/lowered.mir" -o "$result/reset.o"
    readelf -r "$result/reset.o" > "$result/relocations.log"
    if nm -u "$result/reset.o" | grep -q .; then
        echo "unexpected undefined symbol in reset object" >&2
        exit 1
    fi
    objdump -d -M i8086 "$result/reset.o" > "$result/disassembly.log"
    objcopy -O binary --only-section=.reset "$result/reset.o" "$result/reset.bin"
    python3 "$source_dir/guest/verify_reset.py" "$result/reset.bin" "$result" "$port" "$byte" \
        > "$result/serial.log"
    cat "$result/serial.log"
}

build_probe com1-r 0x3f8 0x52
build_probe com1-z 0x3f8 0x5a --features alternate-byte
build_probe com2-q 0x2f8 0x51 --features com2

# The lowerer must reject an incompatible call instead of silently emitting code.
python3 - "$out/com1-r/before.mir" "$tmp/invalid.mir" <<'PY'
from pathlib import Path
import sys
source = Path(sys.argv[1]).read_text()
old = "4, $noreg, 82 :: (store (s32) into stack + 4)"
assert source.count(old) == 1
Path(sys.argv[2]).write_text(source.replace(old, "4, $noreg, 256 :: (store (s32) into stack + 4)"))
PY
if "$tmp/lower-port-io" "$tmp/invalid.mir" "$tmp/invalid-out.mir" > "$out/rejection.log" 2>&1; then
    echo "unexpected acceptance of out-of-range port byte" >&2
    exit 1
fi
test ! -e "$tmp/invalid-out.mir"
grep -F "port byte is out of range" "$out/rejection.log"
