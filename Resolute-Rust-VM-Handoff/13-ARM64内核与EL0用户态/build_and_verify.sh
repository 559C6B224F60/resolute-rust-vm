#!/usr/bin/env bash
set -euo pipefail
umask 022
export LC_ALL=C
export PATH="/opt/cargo/bin:$PATH"
export RUSTUP_HOME=${RUSTUP_HOME:-/opt/rustup}
export CARGO_HOME=${CARGO_HOME:-/opt/cargo}
export RUSTUP_TOOLCHAIN=nightly-2026-07-21

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
U=$ROOT/"12-Rust包管理与用户态"
V10=$ROOT/"14-Rust核心系统重写"
A=$ROOT/"13-ARM64内核与EL0用户态"
UX=$ROOT/"15-生产级可用性-arm64"
DEST=${1:-"$A/build"}
EV=${RESOLUTE_BUILD_EVIDENCE:-"$A/evidence"}
if [[ -e "$DEST" || -L "$DEST" ]]; then
    printf 'Build destination already exists: %s\n' "$DEST" >&2
    exit 2
fi
TMP=$(mktemp -d)
trap 'rm -rf -- "$TMP"' EXIT
OUT=$TMP/dist
mkdir -p "$TMP/deb/DEBIAN" "$TMP/deb/usr/bin" "$TMP/rootfs" "$OUT" "$EV"

echo "=== 2. Build ARM64 EL1->EL0 kernel ROM ==="
python3 -B "$A/tools/build.py" --out "$OUT"

echo "=== 3. Cross-compile #![no_std] EL0 aarch64-unknown-none-softfloat userspace ==="
RT_LD="$U/resolute-os-rt/user-aarch64.ld"
for pkg in resolute-rescue resolute-corebox resolute-dpkg-pure resolute-hello \
    resolute-sysbox resolute-apt resolute-gpgv; do
    case "$pkg" in resolute-sysbox|resolute-apt|resolute-gpgv) base="$V10" ;; *) base="$U" ;; esac
    CARGO_PROFILE_RELEASE_STRIP=none \
        RUSTFLAGS="-C link-arg=-T$RT_LD -C relocation-model=static -C panic=abort" \
        cargo build --manifest-path "$base/$pkg/Cargo.toml" --offline --locked \
        --release --target aarch64-unknown-none-softfloat --target-dir "$TMP/unstripped"
    install -m 0755 "$TMP/unstripped/aarch64-unknown-none-softfloat/release/$pkg" "$OUT/$pkg-aarch64"
    "${LLVM_STRIP:-/usr/lib/llvm-22/bin/llvm-strip}" --strip-all "$OUT/$pkg-aarch64"
done

echo "=== 4. Package arm64 hello-resolute_2.10-1_arm64.deb (-Zgzip) & populate 16 MiB rootfs.ext2 ==="
cp "$OUT/resolute-hello-aarch64" "$TMP/deb/usr/bin/hello"
chmod 0755 "$TMP/deb/usr/bin/hello"
cat > "$TMP/deb/DEBIAN/control" <<'EOF'
Package: hello-resolute
Version: 2.10-1
Architecture: arm64
Priority: optional
Section: devel
Maintainer: Resolute Pure-Rust Project <root@localhost>
Description: Pure-Rust zero-libc ARM64 EL0 Hello package
EOF

RF="$TMP/rootfs"
mkdir -p "$RF/usr/bin" "$RF/usr/sbin" "$RF/usr/local/bin" "$RF/usr/local/sbin" \
    "$RF/etc" "$RF/var/lib/dpkg/info" "$RF/var/cache/apt/archives" \
    "$RF/proc" "$RF/sys" "$RF/dev" "$RF/run" "$RF/tmp" "$RF/root"
chmod 1777 "$RF/tmp"
chmod 0700 "$RF/root"
ln -s usr/bin "$RF/bin"
ln -s usr/sbin "$RF/sbin"

cp "$OUT/resolute-rescue-aarch64" "$RF/usr/sbin/init"
cp "$OUT/resolute-rescue-aarch64" "$RF/usr/bin/sh"
chmod 0755 "$RF/usr/sbin/init" "$RF/usr/bin/sh"

cp "$OUT/resolute-corebox-aarch64" "$RF/usr/bin/corebox"
chmod 0755 "$RF/usr/bin/corebox"
for app in cat chmod cp echo env false head ln ls mkdir mv printf ps pwd rm sync tail test true uname vm-status wc; do
    ln -sf corebox "$RF/usr/bin/$app"
done

cp "$OUT/resolute-sysbox-aarch64" "$RF/usr/bin/sysbox"
chmod 0755 "$RF/usr/bin/sysbox"
for app in sort uniq cut tr tee dd stat df du basename dirname realpath readlink seq yes expr awk ed grep egrep fgrep sed diff cmp find xargs tar gzip gunzip zcat sha256sum sha512sum md5sum dpkg-divert hostname which run-parts ischroot tempfile clear nproc free uptime pgrep pkill vmstat kill; do
    ln -sf sysbox "$RF/usr/bin/$app"
done

cp "$OUT/resolute-dpkg-pure-aarch64" "$RF/usr/bin/dpkg"
cp "$OUT/resolute-dpkg-pure-aarch64" "$RF/usr/bin/dpkg-query"
chmod 0755 "$RF/usr/bin/dpkg" "$RF/usr/bin/dpkg-query"
ln -sf dpkg "$RF/usr/bin/dpkg-trigger"

install -m 0755 "$OUT/resolute-gpgv-aarch64" "$RF/usr/bin/gpgv"
install -m 0755 "$OUT/resolute-apt-aarch64" "$RF/usr/bin/apt-get"
ln -sf apt-get "$RF/usr/bin/apt-cache"
ln -sf apt-get "$RF/usr/bin/apt"
ln -sf apt-get "$RF/usr/bin/fetch"
mkdir -p "$RF/usr/lib/apt" "$RF/etc/apt/sources.list.d" "$RF/var/lib/apt/lists/partial"
ln -sf /usr/bin/apt-get "$RF/usr/lib/apt/apt-helper"
: > "$RF/etc/apt/sources.list"
printf 'nameserver 10.0.2.3\n' > "$RF/etc/resolv.conf"

dpkg-deb --root-owner-group -Zgzip -b "$TMP/deb" "$RF/var/cache/apt/archives/hello-resolute_2.10-1_arm64.deb" >/dev/null

cat > "$RF/etc/os-release" <<'EOF'
PRETTY_NAME="Ubuntu 26.04 LTS (Resolute Pure-Rust ARM64 EL0)"
NAME="Ubuntu"
VERSION_ID="26.04"
VERSION="26.04 LTS (Resolute Raccoon)"
ID=ubuntu
ID_LIKE=debian
EOF
printf 'root:x:0:0:root:/root:/bin/sh\n' > "$RF/etc/passwd"
printf '/bin/sh\n' > "$RF/etc/shells"
cat > "$RF/var/lib/dpkg/status" <<'EOF'
Package: resolute-pure-base
Status: install ok installed
Priority: required
Section: base
Maintainer: Resolute Pure-Rust Project <root@localhost>
Architecture: arm64
Version: 26.04+resolute1.0
Description: Zero-libc no_std Pure-Rust ARM64 EL0 Ubuntu 26.04 compatible userspace
EOF

terminal="$TMP/terminal-build"
mkdir -p "$terminal"
cp -r "$U/resolute-rescue" "$terminal/resolute-rescue"
ln -s "$U/resolute-os-rt" "$terminal/resolute-os-rt"
patch --batch -d "$terminal/resolute-rescue" -p1 < "$UX/terminal/rescue-line.patch"
cp "$UX/terminal/"*.rs "$terminal/resolute-rescue/src/"
RUSTFLAGS="-C link-arg=-T$RT_LD -C relocation-model=static -C panic=abort"
export RUSTFLAGS
CARGO_PROFILE_RELEASE_STRIP=none \
    cargo build --offline --manifest-path "$terminal/resolute-rescue/Cargo.toml" --locked \
    --release --target aarch64-unknown-none-softfloat --target-dir "$TMP/terminal-target"
install -m 0755 "$TMP/terminal-target/aarch64-unknown-none-softfloat/release/resolute-rescue" "$RF/usr/bin/sh"
"${LLVM_STRIP:-/usr/lib/llvm-22/bin/llvm-strip}" --strip-all "$RF/usr/bin/sh"
install -m 0755 "$RF/usr/bin/sh" "$RF/usr/sbin/init"
cargo build --offline --locked --manifest-path "$UX/vi/Cargo.toml" \
    --release --target aarch64-unknown-none-softfloat --target-dir "$TMP/terminal-target"
install -m 0755 "$TMP/terminal-target/aarch64-unknown-none-softfloat/release/resolute-vi-arm64" "$RF/usr/bin/vi"
"${LLVM_STRIP:-/usr/lib/llvm-22/bin/llvm-strip}" --strip-all "$RF/usr/bin/vi"

cargo build --offline --locked --manifest-path "$UX/vm-share/Cargo.toml" \
    --release --target aarch64-unknown-none-softfloat --target-dir "$TMP/terminal-target"
install -m 0755 "$TMP/terminal-target/aarch64-unknown-none-softfloat/release/vm-share" "$RF/usr/bin/vm-share"
"${LLVM_STRIP:-/usr/lib/llvm-22/bin/llvm-strip}" --strip-all "$RF/usr/bin/vm-share"

TLS_MANIFEST="$UX/resolute-https-arm64/Cargo.toml"
RUSTFLAGS="--cfg getrandom_backend=\"custom\" -C link-arg=-T$RT_LD -C relocation-model=static -C panic=abort" \
    cargo build --manifest-path "$TLS_MANIFEST" --locked --release \
    --target aarch64-unknown-none-softfloat --target-dir "$TMP/tls"
install -D -m 0755 "$TMP/tls/aarch64-unknown-none-softfloat/release/resolute-https" \
    "$RF/usr/lib/resolute/resolute-https"
"${LLVM_STRIP:-/usr/lib/llvm-22/bin/llvm-strip}" --strip-all "$RF/usr/lib/resolute/resolute-https"
for app in date sleep; do
    ln -s sysbox "$RF/usr/bin/$app"
done

echo "=== 5. Audit ARM64 ELFs (unstripped symbol table: 0 dynamic INTERP / 0 libc / aarch64 only) ==="
AUDIT="$EV/arm64-elf-audit.tsv"
printf "path\tsize_bytes\tpt_interp\tunstripped_undef_syms\tlibc_syms\tfile_desc\n" > "$AUDIT"
export ROOTFS="$RF" AUDIT UNSTRIP="$TMP/unstripped/aarch64-unknown-none-softfloat/release" TLS_UNSTRIP="$TMP/tls/aarch64-unknown-none-softfloat/release/resolute-https"
export TERMINAL_UNSTRIP="$TMP/terminal-target/aarch64-unknown-none-softfloat/release" DEB_HELLO="$TMP/deb/usr/bin/hello"
python3 - <<'PY'
import os, subprocess
from pathlib import Path

rf = Path(os.environ["ROOTFS"])
unstrip = Path(os.environ["UNSTRIP"])
terminal_unstrip = Path(os.environ["TERMINAL_UNSTRIP"])
map_unstrip = {
    "/usr/lib/resolute/resolute-https": Path(os.environ["TLS_UNSTRIP"]),
    "/usr/bin/corebox": unstrip / "resolute-corebox",
    "/usr/bin/sysbox": unstrip / "resolute-sysbox",
    "/usr/bin/dpkg": unstrip / "resolute-dpkg-pure",
    "/usr/bin/dpkg-query": unstrip / "resolute-dpkg-pure",
    "/usr/bin/sh": terminal_unstrip / "resolute-rescue",
    "/usr/bin/vi": terminal_unstrip / "resolute-vi-arm64",
    "/usr/bin/vm-share": terminal_unstrip / "vm-share",
    "/usr/bin/gpgv": unstrip / "resolute-gpgv",
    "/usr/bin/apt-get": unstrip / "resolute-apt",
    "/usr/sbin/init": terminal_unstrip / "resolute-rescue",
}
targets = []
for p in sorted(rf.rglob("*")):
    if not p.is_symlink() and p.is_file() and p.read_bytes()[:4] == b"\x7fELF":
        targets.append(("/" + str(p.relative_to(rf)), p))
targets.append(("/var/cache/apt/archives/hello-resolute.deb:/usr/bin/hello", Path(os.environ["DEB_HELLO"])))

rows = []
for rel, p in targets:
    ph = subprocess.check_output(["readelf", "-l", str(p)], text=True)
    if "INTERP" in ph:
        raise RuntimeError(f"Dynamic INTERP found in {rel}")
    upath = unstrip / "resolute-hello" if rel.endswith("/hello") else map_unstrip[rel]
    nm_u = subprocess.check_output(["nm", "-u", str(upath)], text=True).strip()
    if nm_u:
        raise RuntimeError(f"Undefined symbols in unstripped {upath.name}: {nm_u}")
    nm_all = subprocess.check_output(["nm", str(upath)], text=True)
    for forbidden in ("__libc_start_main", "__musl_", "glibc_"):
        if forbidden in nm_all:
            raise RuntimeError(f"Forbidden libc symbol {forbidden} in {upath.name}")
    fdesc = subprocess.check_output(["file", "-b", str(p)], text=True).strip().replace("\t", " ")
    if "ARM aarch64" not in fdesc:
        raise RuntimeError(f"Non-AArch64 ELF {rel}: {fdesc}")
    rows.append(f"{rel}\t{p.stat().st_size}\tnone\tnone\tnone\t{fdesc}")
with open(os.environ["AUDIT"], "a") as f:
    for r in rows:
        f.write(r + "\n")
print(f"ARM64 ELF AUDIT PASSED: {len(rows)} AArch64 static no_std ELFs (incl. .deb hello), 0 unstripped undefined symbols, 0 libc/musl.")
PY
cat "$AUDIT"

truncate -s 16M "$OUT/rootfs.ext2"
mke2fs -q -F -t ext2 -b 4096 -I 256 -m 0 -O none,filetype,sparse_super,large_file \
    -L RESOLUTE -d "$RF" "$OUT/rootfs.ext2"
e2fsck -fn "$OUT/rootfs.ext2"

echo "=== 6. Boot & verify ARM64 EL0 QEMU virt-10.0 at 8 MiB and 16 MiB ==="
python3 -Bu "$A/verify_arm64.py" --rom "$OUT/resolute-arm64-v02.rom" --disk "$OUT/rootfs.ext2" --evidence "$EV"
cat "$EV/arm64-summary.log"
unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY
python3 -Bu "$A/verify_arm64_net.py" --rom "$OUT/resolute-arm64-v02.rom" \
    --disk "$OUT/rootfs.ext2" --evidence "$EV/network" --wide-window --dns | tee "$EV/arm64-network-summary.log"
(
    cd "$OUT"
    sha256sum -- ./*-aarch64
) > "$OUT/SHA256SUMS-RUST-BUILD"

mv -T --no-clobber "$OUT" "$DEST"
test ! -e "$OUT"
echo "STAGE 4 ARM64 EL0 KERNEL & WRITABLE EXT2 VERIFIED: $DEST"
