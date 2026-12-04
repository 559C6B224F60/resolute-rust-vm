#!/usr/bin/env bash
set -euo pipefail
umask 022
here=$(cd -- "$(dirname -- "$0")" && pwd)
root=${1:?rootfs directory required}
target=${2:?cargo build directory required}
runtime="$here/../12-Rust包管理与用户态/resolute-os-rt"

RUSTFLAGS="-C link-arg=-T$runtime/user-aarch64.ld -C relocation-model=static -C panic=abort" \
    env -u LD_PRELOAD -u FAKEROOTKEY cargo build --offline --locked --release --target aarch64-unknown-none-softfloat \
    --manifest-path "$here/vm-init/Cargo.toml" --target-dir "$target"
RUSTFLAGS="-Zunstable-options -Clinker=rust-lld -Clinker-flavor=gnu-lld -Clink-self-contained=yes" \
    env -u LD_PRELOAD -u FAKEROOTKEY cargo build --offline --locked --release --target aarch64-unknown-linux-musl \
    --manifest-path "$here/vm-maint/Cargo.toml" --target-dir "$target"

RUSTFLAGS="-C link-arg=-T$runtime/user-aarch64.ld -C relocation-model=static -C panic=abort" \
    env -u LD_PRELOAD -u FAKEROOTKEY cargo build --offline --locked --release --target aarch64-unknown-none-softfloat \
    --manifest-path "$here/vm-share/Cargo.toml" --target-dir "$target"
install -D -m 0755 "$target/aarch64-unknown-none-softfloat/release/vm-share" "$root/usr/local/bin/vm-share"
"${LLVM_STRIP:-/usr/lib/llvm-22/bin/llvm-strip}" --strip-all "$root/usr/local/bin/vm-share"

apt_source=$(mktemp -d)
trap 'rm -rf -- "$apt_source"' EXIT
mkdir -p "$apt_source/14" "$apt_source/12-Rust包管理与用户态"
cp -r "$here/../14-Rust核心系统重写/resolute-apt" "$apt_source/14/resolute-apt"
ln -s "$runtime" "$apt_source/12-Rust包管理与用户态/resolute-os-rt"
ln -s "$here/../14-Rust核心系统重写/resolute-nostd-core" "$apt_source/14/resolute-nostd-core"
patch --batch -d "$apt_source/14/resolute-apt" -p1 < "$here/apt-progress.patch"
RUSTFLAGS="-C link-arg=-T$runtime/user-aarch64.ld -C relocation-model=static -C panic=abort" \
    env -u LD_PRELOAD -u FAKEROOTKEY cargo build --offline --locked --release --target aarch64-unknown-none-softfloat \
    --manifest-path "$apt_source/14/resolute-apt/Cargo.toml" --target-dir "$target"
install -D -m 0755 "$target/aarch64-unknown-none-softfloat/release/resolute-apt" "$root/usr/local/bin/resolute-apt"

install -D -m 0755 "$target/aarch64-unknown-none-softfloat/release/vm-init" "$root/usr/local/sbin/vm-init"
install -D -m 0755 "$target/aarch64-unknown-linux-musl/release/vm-maint" "$root/usr/local/sbin/vm-maint"
install -D -m 0644 "$here/ubuntu-overlay/etc/resolute-shellrc" "$root/etc/resolute-shellrc"
install -d "$root/usr/local/bin" "$root/usr/bin"
for app in vm-service vm-doctor vm-top tty-resize; do
    ln -sfn ../sbin/vm-maint "$root/usr/local/bin/$app"
done
ln -sfn ../local/sbin/vm-maint "$root/usr/bin/apt"
