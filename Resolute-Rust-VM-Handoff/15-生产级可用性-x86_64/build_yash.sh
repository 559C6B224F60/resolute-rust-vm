#!/usr/bin/env bash
set -euo pipefail
UX=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(dirname "$UX")
OUT=${1:?usage: build_yash.sh OUTPUT_FILE}
WORK=$(mktemp -d)
trap 'rm -rf -- "$WORK"' EXIT
BASE="$ROOT/Resolute-Rust-VM-0.7.zip"
unzip -p "$BASE" userspace/yash-3.8.0-src.tar.gz | tar xzf - -C "$WORK"
mkdir -p "$WORK/.cargo"
for crate in yash-env-0.17.3 yash-semantics-0.21.0; do
    mkdir -p "$WORK/patched/$crate"
    cp -R "$WORK/vendor/$crate/." "$WORK/patched/$crate/"
done
unzip -p "$BASE" userspace/yash-debian-local.patch | patch --batch -d "$WORK" -p1
patch --batch -d "$WORK" -p1 < "$UX/yash-history.patch"
cat > "$WORK/.cargo/config.toml" <<'TOML'
[source.crates-io]
replace-with = "bundled"
[source.bundled]
directory = "vendor"
TOML
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-nightly-2026-07-21}
(
    cd "$WORK"
    export CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
    export CARGO_PROFILE_RELEASE_STRIP=symbols CARGO_PROFILE_RELEASE_PANIC=abort
    cargo build --offline --locked --release --target x86_64-unknown-linux-musl \
        --manifest-path yash-cli-3.8.0/Cargo.toml --target-dir "$WORK/target" --bin yash3
)
install -D -m 0755 "$WORK/target/x86_64-unknown-linux-musl/release/yash3" "$OUT"
