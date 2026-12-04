#!/usr/bin/env bash
set -euo pipefail
# GNU tar and mke2fs need the archive's original UID/GID, even for a
# build launched by an unprivileged user on the host.
if (( EUID != 0 )); then
    if ! command -v fakeroot >/dev/null 2>&1; then
        printf '%s\n' 'Install fakeroot or run the rootfs build as root to preserve Ubuntu ownership.' >&2
        exit 1
    fi
    exec fakeroot -- bash "$0" "$@"
fi
umask 022
export LC_ALL=C RUSTUP_TOOLCHAIN=nightly-2026-07-21
export PATH="/opt/cargo/bin:$PATH"
export RUSTUP_HOME=${RUSTUP_HOME:-/opt/rustup} CARGO_HOME=${CARGO_HOME:-/opt/cargo}
here=$(cd -- "$(dirname -- "$0")" && pwd)
root_source=$(cd -- "$here/../.." && pwd)
base=${RESOLUTE_UBUNTU_BASE_ARM64:?path to the verified Ubuntu 26.04 arm64 base tar.gz}
dest=${1:-"$root_source/resolute-ubuntu-arm64"}
test ! -e "$dest"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
kernel_dir=${RESOLUTE_ARM64_KERNEL_BUILD:-"$work/kernel"}
micro=${RESOLUTE_ARM64_MICRO_BUILD:-"$work/micro"}
tools=${RESOLUTE_ARM64_MUSL_BUILD:-"$work/compat/aarch64-unknown-linux-musl/release"}
musl_flags="-Zunstable-options -Clinker=rust-lld -Clinker-flavor=gnu-lld -Clink-self-contained=yes"
if [[ ! -f "$kernel_dir/resolute-arm64-kernel" ]]; then
    bash "$here/build.sh" "$kernel_dir"
fi
if [[ ! -f "$micro/resolute-apt-aarch64" ]]; then
    RESOLUTE_BUILD_EVIDENCE="$work/micro-evidence" bash "$here/../build_and_verify.sh" "$micro"
fi
if [[ -z "${RESOLUTE_ARM64_MUSL_BUILD:-}" ]]; then
    for pkg in "$root_source/14-Rust核心系统重写/resolute-https" \
        "$root_source/14-Rust核心系统重写/resolute-tar" \
        "$root_source/12-Rust包管理与用户态/resolute-dpkg" \
        "$root_source/12-Rust包管理与用户态/resolute-dpkg-query"; do
        RUSTFLAGS="$musl_flags" \
            env -u LD_PRELOAD -u FAKEROOTKEY cargo build --offline --locked --release --target aarch64-unknown-linux-musl \
            --manifest-path "$pkg/Cargo.toml" --target-dir "$work/compat"
    done
fi
root=$work/rootfs
dist=$work/dist
mkdir "$root" "$dist"
printf 'b2b46a37324ea1954e93f293fe6d7c2241daf2fc298c4022e6e4caceeed74cab  %s\n' "$base" | sha256sum -c -
tar --numeric-owner --same-owner -xzpf "$base" -C "$root"
unzip -q "$root_source/Resolute-Rust-VM-0.7.zip" 'userspace/*' 'src/deb-stream/*' \
    'tools/userspace.sh' -d "$work/userspace"
sed -i -e 's/x86_64-unknown-linux-musl/aarch64-unknown-linux-musl/g' \
    -e '/^\.\/tools\/build-init\.sh /d' "$work/userspace/tools/userspace.sh"
# Apply the ARM64 history adapter to the staged, pinned yash source.
export RESOLUTE_YASH_HISTORY_PATCH="$root_source/15-生产级可用性-arm64/yash-history.patch"
sed -i '/^patch .*yash-debian-local.patch/a patch --batch -d "$shell_src" -p1 < "$RESOLUTE_YASH_HISTORY_PATCH"' \
    "$work/userspace/tools/userspace.sh"
(
    cd "$work/userspace"
    # Cross compilation does not need simulated ownership or interposed libc.
    unset LD_PRELOAD FAKEROOTKEY
    STAGE="$work/userland" RUSTFLAGS="$musl_flags" sh tools/userspace.sh
)
install -d "$root/usr/lib/resolute" "$root/usr/local/bin" "$root/usr/local/sbin" \
    "$root/var/lib/apt/lists/partial" "$root/var/cache/apt/archives/partial"
ln -s ../sbin/vm-init "$root/usr/local/bin/vm-status"
install -m 0755 "$micro/resolute-rescue-aarch64" "$root/usr/local/sbin/resolute-rescue"
install -m 0755 "$micro/resolute-corebox-aarch64" "$root/usr/local/bin/resolute-corebox"
install -m 0755 "$micro/resolute-sysbox-aarch64" "$root/usr/local/bin/resolute-sysbox"
install -m 0755 "$micro/resolute-apt-aarch64" "$root/usr/local/bin/resolute-apt"
install -m 0755 "$work/userland/overlay/usr/local/bin/yash3" "$root/usr/local/bin/yash3"
for name in dpkg dpkg-deb dpkg-query gpgv tar; do
    dpkg-divert --admindir "$root/var/lib/dpkg" --quiet --local --add --no-rename \
        --divert "/usr/lib/resolute/$name.distrib" "/usr/bin/$name"
    mv "$root/usr/bin/$name" "$root/usr/lib/resolute/$name.distrib"
done
install -m 0755 "$micro/resolute-gpgv-aarch64" "$root/usr/bin/gpgv"
install -m 0755 "$tools/dpkg" "$root/usr/bin/dpkg"
install -m 0755 "$tools/dpkg-query" "$root/usr/bin/dpkg-query"
install -m 0755 "$work/userland/overlay/usr/bin/dpkg-deb" "$root/usr/bin/dpkg-deb"
install -m 0755 "$tools/tar" "$root/usr/bin/tar"
install -m 0755 "$tools/resolute-https" "$root/usr/lib/resolute/resolute-https"
sed -i 's@^\(root:[^:]*:0:.*:\)/bin/bash$@\1/usr/local/bin/yash3@' "$root/etc/passwd"
printf '%s\n' /usr/local/bin/yash3 >> "$root/etc/shells"
rm -f "$root/etc/resolv.conf"
printf 'nameserver 10.0.2.3\n' > "$root/etc/resolv.conf"
printf '127.0.0.1 localhost resolute\n' > "$root/etc/hosts"
printf 'resolute\n' > "$root/etc/hostname"
cat > "$root/etc/apt/sources.list.d/ubuntu.sources" <<'EOF'
Types: deb
URIs: https://ports.ubuntu.com/ubuntu-ports
Suites: resolute resolute-updates resolute-backports resolute-security
Components: main universe restricted multiverse
Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg
EOF
python3 "$root_source/14-Rust核心系统重写/stage_rust_apt.py" "$root"
bash "$root_source/15-生产级可用性-arm64/stage-ubuntu.sh" "$root" "$work/target"
sha256sum "$root/usr/local/sbin/vm-maint" "$root/usr/local/sbin/vm-init" "$root/usr/local/sbin/resolute-rescue" \
    "$root/usr/local/bin/resolute-corebox" "$root/usr/local/bin/resolute-sysbox" \
    "$root/usr/local/bin/yash3" "$root/usr/bin/dpkg-deb" \
    "$root/usr/local/bin/resolute-apt" "$root/usr/bin/gpgv" "$root/usr/bin/dpkg" \
    "$root/usr/bin/dpkg-query" "$root/usr/bin/tar" "$root/usr/lib/resolute/resolute-https" |
    sed "s|$root/||" > "$dist/SHA256SUMS-RUST-BUILD"
mkdir -p "$work/image"
raw="$work/image/rootfs.ext2"
truncate -s 2G "$raw"
mke2fs -q -F -t ext2 -b 4096 -I 256 -m 0 -O none,filetype,sparse_super,large_file \
    -L RESOLUTE-ARM64 -d "$root" "$raw"
e2fsck -fn "$raw"
qemu-img convert -c -f raw -O qcow2 "$raw" "$dist/resolute-ubuntu-arm64.qcow2"
qemu-img check -q "$dist/resolute-ubuntu-arm64.qcow2"
qemu-img compare -q -f raw -F qcow2 "$raw" "$dist/resolute-ubuntu-arm64.qcow2"
cp "$kernel_dir/resolute-arm64-kernel" "$kernel_dir/vdso_aarch64.so" "$dist"
mv -T --no-clobber "$dist" "$dest"
test ! -e "$dist"
