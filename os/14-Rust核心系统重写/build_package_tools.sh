#!/usr/bin/env bash
set -euo pipefail
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
root=$(dirname "$here")
userland="$root/12-Rust包管理与用户态"
mode=${1:?usage: build_package_tools.sh compat|micro}
case "$mode" in compat|micro) ;; *) exit 2 ;; esac
dest=${2:-"$here/bin"}
target=${RESOLUTE_CARGO_TARGET_DIR:-}
if [[ -z "$target" ]]; then
    target=$(mktemp -d)
    trap 'rm -rf -- "$target"' EXIT
fi
mkdir -p "$dest"
export RUSTUP_TOOLCHAIN=nightly-2026-07-21

build() {
    local source=$1 package=$2 destination=$3
    RUSTFLAGS="-C link-arg=-T$userland/resolute-os-rt/user-x86_64.ld -C relocation-model=static -C panic=abort" \
        cargo build --locked --release --target x86_64-unknown-none \
        --manifest-path "$source/$package/Cargo.toml" --target-dir "$target"
    install -m 0755 "$target/x86_64-unknown-none/release/$package" "$destination"
}

for package in resolute-apt resolute-gpgv resolute-sysbox; do
    build "$here" "$package" "$dest/$package"
done
case "$mode" in
    micro) build "$userland" resolute-dpkg-pure "$userland/bin/resolute-dpkg-pure" ;;
    compat)
        for spec in "$here:resolute-https:resolute-https" "$here:resolute-tar:tar" \
            "$userland:resolute-dpkg:dpkg" "$userland:resolute-dpkg-query:dpkg-query"; do
            source=${spec%%:*}
            spec=${spec#*:}
            package=${spec%%:*}
            binary=${spec#*:}
            cargo build --locked --release --target x86_64-unknown-linux-musl \
                --manifest-path "$source/$package/Cargo.toml" --target-dir "$target"
            install -m 0755 "$target/x86_64-unknown-linux-musl/release/$binary" "$dest/$package"
        done
        for package in vm-init resolute-rescue resolute-corebox; do
            build "$userland" "$package" "$dest/$package"
        done
        ;;
esac
