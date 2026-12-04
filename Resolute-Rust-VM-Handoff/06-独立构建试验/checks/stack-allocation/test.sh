#!/bin/sh
# Run from an extracted candidate project after a complete build.
set -eu
qa=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
project=$(CDPATH='' cd -- "$qa/../.." && pwd)
build=$(CDPATH='' cd -- "${1:?Supply the completed build directory}" && pwd)
disk="$build/image/resolute-rust.qcow2"
test -s "$disk"
export RUSTUP_TOOLCHAIN=nightly-2026-07-21
export VDSO_LIBRARY_DIR="$build/deps/linux_vdso"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/asterinas"
# Clone the source only. The QA patch lives outside kernel/*.patch.
tar -C "$build/asterinas" --exclude=./target -cf "$tmp/source.tar" .
tar -C "$tmp/asterinas" -xf "$tmp/source.tar"
ln -s "$build/deps" "$tmp/deps"
patch -s -d "$tmp/asterinas" -p1 < "$qa/return-no-memory.patch"
export CARGO_TARGET_DIR="$tmp/target"
(cd "$tmp/asterinas" && "$project/kernel/build.sh")
objcopy --strip-debug "$tmp/target/x86_64-unknown-none/release/resolute-boot" "$tmp/kernel.elf"
python3 "$project/tools/direct-kernel.py" "$tmp/kernel.elf" "$tmp/resolute-kernel"
python3 -B "$qa/run.py" "$project" "$disk" "$tmp/resolute-kernel"
