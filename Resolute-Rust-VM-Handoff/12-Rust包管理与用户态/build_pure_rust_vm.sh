#!/usr/bin/env bash
set -euo pipefail
umask 022
export LC_ALL=C
export PATH="/opt/cargo/bin:$PATH"
export RUSTUP_HOME="${RUSTUP_HOME:-/opt/rustup}"
export CARGO_HOME="${CARGO_HOME:-/opt/cargo}"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-nightly-2026-07-21}"

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
U=$ROOT/"12-Rust包管理与用户态"
V10=$ROOT/"14-Rust核心系统重写"
DEST=${1:-"$ROOT/resolute-pure-rust-x86_64"}
if [[ -e "$DEST" || -L "$DEST" ]]; then
    printf 'Build destination already exists: %s\n' "$DEST" >&2
    exit 2
fi
UX="$ROOT/15-生产级可用性-x86_64"
EV=${RESOLUTE_BUILD_EVIDENCE:-"$ROOT/../验收证据/v3.0-x86_64"}
TMP=$(mktemp -d)
trap 'rm -rf -- "$TMP"' EXIT
OUT="$TMP/dist"
mkdir -p "$TMP/deb/DEBIAN" "$TMP/deb/usr/bin" "$TMP/rootfs" "$TMP/bin" "$OUT" "$EV"

if [[ -n "${RESOLUTE_X86_BOOT_STAGE:-}" ]]; then
    ln -s -- "$RESOLUTE_X86_BOOT_STAGE" "$TMP/boot"
else
    bash "$U/build_pure_rust_kernel.sh" --stage "$TMP/boot"
fi
if [[ -n "${RESOLUTE_X86_UX_BIN:-}" ]]; then
    UX_BIN=$RESOLUTE_X86_UX_BIN
else
    UX_BIN="$TMP/ux-bin"
    bash "$UX/build_userspace.sh" "$UX_BIN"
fi

# The installed ELFs and the symbol-table audit come from the same builds.
RT_LD="$U/resolute-os-rt/user-x86_64.ld"
export CARGO_PROFILE_RELEASE_STRIP=none
export RUSTFLAGS="-C link-arg=-T$RT_LD -C relocation-model=static -C panic=abort"
for pkg in resolute-corebox resolute-dpkg-pure resolute-hello \
    resolute-sysbox resolute-gpgv; do
    case "$pkg" in resolute-sysbox|resolute-gpgv) base="$V10" ;; *) base="$U" ;; esac
    cargo build --manifest-path "$base/$pkg/Cargo.toml" \
        --locked --release --target x86_64-unknown-none --target-dir "$TMP/unstripped"
    install -m 0755 "$TMP/unstripped/x86_64-unknown-none/release/$pkg" "$TMP/bin/$pkg"
    strip --strip-all "$TMP/bin/$pkg"
done
install -m 0755 "$TMP/bin/resolute-hello" "$TMP/deb/usr/bin/hello"

cat > "$TMP/deb/DEBIAN/control" <<'EOF'
Package: hello-resolute
Version: 2.10-1
Architecture: amd64
Priority: optional
Section: devel
Maintainer: Resolute Pure-Rust Project <root@localhost>
Description: Pure-Rust zero-libc Hello package for Resolute 26.04 VM
EOF

echo "=== 2. Assemble 100% Pure-Rust rootfs tree (ZERO ubuntu-base / glibc / musl) ==="
RF="$TMP/rootfs"
mkdir -p "$RF/usr/bin" "$RF/usr/sbin" "$RF/usr/local/bin" "$RF/usr/local/sbin" \
    "$RF/etc" "$RF/var/lib/dpkg/info" "$RF/var/cache/apt/archives" \
    "$RF/proc" "$RF/sys" "$RF/dev/pts" "$RF/run" "$RF/tmp" "$RF/root"
chmod 1777 "$RF/tmp"
chmod 0700 "$RF/root"
ln -s usr/bin "$RF/bin"
ln -s usr/sbin "$RF/sbin"

ln -s ../sbin/vm-init "$RF/usr/local/bin/vm-status"

cp "$TMP/bin/resolute-corebox" "$RF/usr/bin/corebox"
cp "$TMP/bin/resolute-corebox" "$RF/usr/local/bin/resolute-corebox"
chmod 0755 "$RF/usr/bin/corebox" "$RF/usr/local/bin/resolute-corebox"
for app in cat chmod cp echo env false head ln ls mkdir mv printf ps pwd rm sync tail test true uname wc; do
    ln -sf corebox "$RF/usr/bin/$app"
done

cp "$TMP/bin/resolute-sysbox" "$RF/usr/bin/sysbox"
chmod 0755 "$RF/usr/bin/sysbox"
for app in sort uniq cut tr tee dd stat df du basename dirname realpath readlink seq yes expr awk ed grep egrep fgrep sed diff cmp find xargs tar gzip gunzip zcat sha256sum sha512sum md5sum dpkg-divert setpriv mount umount hostname which run-parts ischroot tempfile clear nproc free uptime pgrep pkill vmstat kill sleep date; do
    ln -sf sysbox "$RF/usr/bin/$app"
done
ln -sf ../bin/sysbox "$RF/usr/sbin/nologin"

cp "$TMP/bin/resolute-dpkg-pure" "$RF/usr/bin/dpkg"
cp "$TMP/bin/resolute-dpkg-pure" "$RF/usr/bin/dpkg-query"
chmod 0755 "$RF/usr/bin/dpkg" "$RF/usr/bin/dpkg-query"
ln -sf dpkg "$RF/usr/bin/dpkg-trigger"

cp "$TMP/bin/resolute-gpgv" "$RF/usr/bin/gpgv"
chmod 0755 "$RF/usr/bin/gpgv"

install -m 0755 "$UX_BIN/stripped/resolute-apt" "$RF/usr/bin/apt-get"
chmod 0755 "$RF/usr/bin/apt-get"
ln -sf apt-get "$RF/usr/bin/apt-cache"
ln -sf apt-get "$RF/usr/bin/apt"
mkdir -p "$RF/usr/lib/apt" "$RF/etc/apt/trusted.gpg.d" "$RF/var/lib/apt/lists/partial"
ln -sf /usr/bin/apt-get "$RF/usr/lib/apt/apt-helper"

: > "$RF/etc/apt/sources.list"
printf 'nameserver 10.0.2.3\n' > "$RF/etc/resolv.conf"

dpkg-deb --root-owner-group -Zgzip -b "$TMP/deb" "$RF/var/cache/apt/archives/hello-resolute_2.10-1_amd64.deb" >/dev/null

cat > "$RF/etc/os-release" <<'EOF'
PRETTY_NAME="Ubuntu 26.04 LTS (Resolute Pure-Rust Zero-Libc)"
NAME="Ubuntu"
VERSION_ID="26.04"
VERSION="26.04 LTS (Resolute Raccoon)"
ID=ubuntu
ID_LIKE=debian
EOF
printf 'root:x:0:0:root:/root:/bin/sh\n' > "$RF/etc/passwd"
printf '/bin/sh\n/usr/local/sbin/resolute-rescue\n' > "$RF/etc/shells"
cat > "$RF/var/lib/dpkg/status" <<'EOF'
Package: resolute-pure-base
Status: install ok installed
Priority: required
Section: base
Maintainer: Resolute Pure-Rust Project <root@localhost>
Architecture: amd64
Version: 26.04+resolute1.0
Description: Zero-libc no_std Pure-Rust Ubuntu 26.04 compatible userspace
EOF

bash "$UX/install_overlay.sh" pure "$RF" "$UX_BIN"
for app in vm-init resolute-rescue resolute-https resolute-x86-ux resolute-apt; do
    built=$app
    if [[ "$app" == vm-init ]]; then built=vm-init-pure; fi
    cp "$UX_BIN/$built" "$TMP/unstripped/x86_64-unknown-none/release/$app"
    cp "$UX_BIN/stripped/$built" "$TMP/bin/$app"
done
if (( $(wc -c < "$TMP/boot/resolute-kernel") >= 3774873 )); then
    echo "Pure Rust kernel has exceeded the 3.6 MiB budget" >&2
    exit 1
fi

echo "=== 3. Audit every executable in pure-Rust rootfs + unstripped symbol tables ==="
AUDIT="$EV/pure-rust-audit.tsv"
printf "path\tsize_bytes\tpt_interp\tunstripped_undef_syms\tlibc_syms\tfile_desc\n" > "$AUDIT"
export ROOTFS="$RF" AUDIT UNSTRIP="$TMP/unstripped/x86_64-unknown-none/release" DEB_HELLO="$TMP/deb/usr/bin/hello"
python3 - <<'PY'
import os, subprocess
from pathlib import Path

rf = Path(os.environ["ROOTFS"])
unstrip = Path(os.environ["UNSTRIP"])
map_unstrip = {
    "/usr/bin/corebox": unstrip / "resolute-corebox",
    "/usr/local/bin/resolute-corebox": unstrip / "resolute-corebox",
    "/usr/bin/sysbox": unstrip / "resolute-sysbox",
    "/usr/bin/dpkg": unstrip / "resolute-dpkg-pure",
    "/usr/bin/dpkg-query": unstrip / "resolute-dpkg-pure",
    "/usr/bin/gpgv": unstrip / "resolute-gpgv",
    "/usr/bin/apt-get": unstrip / "resolute-apt",
    "/usr/lib/resolute/resolute-https": unstrip / "resolute-https",
    "/usr/bin/sh": unstrip / "resolute-rescue",
    "/usr/local/sbin/resolute-rescue": unstrip / "resolute-rescue",
    "/usr/local/sbin/vm-init": unstrip / "vm-init",
    "/usr/sbin/init": unstrip / "vm-init",
    "/usr/bin/resolute-x86-ux": unstrip / "resolute-x86-ux",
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
    rows.append(f"{rel}\t{p.stat().st_size}\tnone\tnone\tnone\t{fdesc}")
with open(os.environ["AUDIT"], "a") as f:
    for r in rows:
        f.write(r + "\n")
print(f"AUDIT PASSED: {len(rows)} ELF payloads (incl. .deb hello), 0 INTERP, 0 unstripped undefined symbols, 0 libc/musl.")
PY
cat "$AUDIT"

echo "=== 4. Create compact 512 MiB sparse ext2 rootfs + ESP GPT disk -> resolute-pure-rust.qcow2 ==="
truncate -s 512M "$TMP/root.ext2"
mke2fs -q -F -t ext2 -b 4096 -I 256 -m 0 -O none,filetype,sparse_super,large_file \
    -L RESOLUTE -d "$RF" "$TMP/root.ext2"
e2fsck -fn "$TMP/root.ext2"

truncate -s 64M "$TMP/efi.fat"
mformat -i "$TMP/efi.fat" -F -v RESOLUTE ::
mmd -i "$TMP/efi.fat" ::/EFI ::/EFI/BOOT
mcopy -i "$TMP/efi.fat" "$TMP/boot/BOOTX64.EFI" ::/EFI/BOOT/BOOTX64.EFI
mcopy -i "$TMP/efi.fat" "$TMP/boot/kernel.elf" ::/kernel

unzip -p "$ROOT/Resolute-Rust-VM-0.7.zip" tools/gpt.py > "$TMP/gpt.py"
python3 "$TMP/gpt.py" "$TMP/efi.fat" "$TMP/root.ext2" "$TMP/disk.raw"
qemu-img convert -c -f raw -O qcow2 "$TMP/disk.raw" "$OUT/resolute-pure-rust.qcow2"
qemu-img check -q "$OUT/resolute-pure-rust.qcow2"

cp "$TMP/boot/bios.bin" "$TMP/boot/BOOTX64.EFI" "$TMP/boot/resolute-kernel" "$OUT/"
cp -R "$TMP/boot/firmware" "$OUT/firmware"
(
    cd "$TMP/bin"
    sha256sum -- ./*
) > "$OUT/SHA256SUMS-RUST-BUILD"

ls -lh "$OUT/"
mv -T --no-clobber "$OUT" "$DEST"
test ! -e "$OUT"
echo "PURE-RUST X86-64 MICRO-IMAGE BUILT CLEANLY: $DEST"
