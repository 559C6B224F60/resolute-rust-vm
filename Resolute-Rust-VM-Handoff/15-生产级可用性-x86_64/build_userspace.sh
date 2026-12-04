#!/usr/bin/env bash
# Build the x86-only overlay binaries and retain their unstripped ELFs for audit.
set -euo pipefail
umask 022
UX=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(dirname "$UX")
U="$ROOT/12-Rust包管理与用户态"
V="$ROOT/14-Rust核心系统重写"
OUT=${1:?usage: build_userspace.sh OUTPUT_DIRECTORY}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-nightly-2026-07-21}
export CARGO_PROFILE_RELEASE_STRIP=none
SCRIPT="$U/resolute-os-rt/user-x86_64.ld"
FLAGS=("-Clink-arg=-T$SCRIPT" -Crelocation-model=static -Cpanic=abort)
export CARGO_ENCODED_RUSTFLAGS
CARGO_ENCODED_RUSTFLAGS=$(IFS=$'\x1f'; printf '%s' "${FLAGS[*]}")
SOURCE=$(mktemp -d)
trap 'rm -rf -- "$SOURCE"' EXIT

# Stage derivatives in temporary source directories. Shared crates stay read-only.
for program in vm-init resolute-rescue; do
    cp -R "$U/$program" "$SOURCE/"
    patch --batch -d "$SOURCE/$program" -p1 < "$UX/$program.patch"
    sed -i.bak "s|path = \"../resolute-os-rt\"|path = \"$U/resolute-os-rt\"|" "$SOURCE/$program/Cargo.toml"
done
cp "$UX/pid1-control.rs" "$SOURCE/vm-init/src/pid1_control.rs"
cp "$UX/rescue-line.rs" "$SOURCE/resolute-rescue/src/rescue_line.rs"
cp "$UX/src/terminal.rs" "$SOURCE/resolute-rescue/src/terminal.rs"
sed -i.bak "/^resolute-os-rt = /a resolute-nostd-core = { path = '$V/resolute-nostd-core' }" "$SOURCE/resolute-rescue/Cargo.toml"

build() {
    local manifest=$1 program=$2 output=$3
    shift 3
    cargo build --release --target x86_64-unknown-none --target-dir "$OUT/build" \
        --manifest-path "$manifest" "$@"
    install -m 0755 "$OUT/build/x86_64-unknown-none/release/$program" "$OUT/$output"
}

build "$UX/Cargo.toml" resolute-x86-ux resolute-x86-ux --locked
build "$SOURCE/vm-init/Cargo.toml" vm-init vm-init-ubuntu --locked
build "$SOURCE/vm-init/Cargo.toml" vm-init vm-init-pure --locked --features pure-shell
build "$SOURCE/resolute-rescue/Cargo.toml" resolute-rescue resolute-rescue

for program in resolute-apt resolute-https-pure; do
    cp -R "$V/$program" "$SOURCE/"
    patch --batch -d "$SOURCE/$program" -p1 < "$UX/$program.patch"
    sed -i.bak -e "s|../../12-Rust包管理与用户态/resolute-os-rt|$U/resolute-os-rt|" \
        -e "s|../resolute-nostd-core|$V/resolute-nostd-core|" "$SOURCE/$program/Cargo.toml"
done
patch --batch -d "$SOURCE/resolute-apt" -p1 < "$UX/resolute-apt-head.patch"
build "$SOURCE/resolute-apt/Cargo.toml" resolute-apt resolute-apt --locked
CARGO_ENCODED_RUSTFLAGS=$'--cfg\x1fgetrandom_backend="custom"\x1f'"$CARGO_ENCODED_RUSTFLAGS" \
    build "$SOURCE/resolute-https-pure/Cargo.toml" resolute-https resolute-https --locked

mkdir -p "$OUT/stripped"
for program in resolute-x86-ux vm-init-ubuntu vm-init-pure resolute-rescue resolute-apt resolute-https; do
    install -m 0755 "$OUT/$program" "$OUT/stripped/$program"
    strip --strip-all "$OUT/stripped/$program"
done
