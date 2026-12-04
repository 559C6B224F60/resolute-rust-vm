#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C
export PATH="/opt/cargo/bin:$PATH"
export RUSTUP_HOME=/opt/rustup
export CARGO_HOME=/opt/cargo
export RUSTUP_TOOLCHAIN=nightly-2026-07-21

ROOT=/work
U=$ROOT/"12-Rust包管理与用户态/bin"
K=$ROOT/"11-深层内核与超轻量x86"
OUT=$ROOT/"resolute-v09-x86_64"
EV=$K/evidence

WORK=/tmp/v09-work
rm -rf "$WORK" "$OUT"
mkdir -p "$WORK" "$OUT" "$EV"

echo "=== 1. Unpack v0.7 source tree into /tmp/v09-work/src ==="
unzip -q "$ROOT/Resolute-Rust-VM-0.7.zip" -d "$WORK/src"
SRC="$WORK/src"

echo "=== 2. Apply Stage 2 kernel & build patches ==="
patch -d "$SRC" -p1 < "$ROOT/06-独立构建试验/patches/build-permissions.patch"
patch -d "$SRC" -p1 < "$ROOT/06-独立构建试验/patches/direct-kernel-architecture.patch"
patch -d "$SRC" -p1 < "$K/patches/vdso-no-global-asm.patch"
cp "$ROOT/06-独立构建试验/kernel/fallible-user-task.patch" "$SRC/kernel/"
cp "$K/patches/discontiguous-kstack.patch" "$SRC/kernel/z-discontiguous-kstack.patch"
cp "$K/patches/ultra-light-pools.patch" "$SRC/kernel/z-ultra-light-pools.patch"
cp -R "$ROOT/06-独立构建试验/checks/." "$SRC/checks/"

echo "=== 3. Integrate Stage 3 pure-Rust userspace & dpkg ==="
python3 - "$SRC" "$U" "$ROOT" <<'PY'
from pathlib import Path
import sys

src, udir, root = map(Path, sys.argv[1:])

# 3.1 Replace build-init.sh with our upgraded vm-init
(src / "tools/build-init.sh").write_text(f"""#!/usr/bin/env bash
set -euo pipefail
mkdir -p "$(dirname "$1")"
cp "{udir}/vm-init" "$1"
chmod 755 "$1"
""")

# 3.2 Update userspace.sh to install resolute-rescue, resolute-corebox, resolute-dpkg-query
us = (src / "tools/userspace.sh").read_text()
us += f"""
cp "{udir}/resolute-rescue" "$STAGE/overlay/usr/local/sbin/resolute-rescue"
chmod 755 "$STAGE/overlay/usr/local/sbin/resolute-rescue"
cp "{udir}/resolute-corebox" "$STAGE/overlay/usr/local/bin/resolute-corebox"
chmod 755 "$STAGE/overlay/usr/local/bin/resolute-corebox"
cp "{udir}/resolute-dpkg-query" "$STAGE/overlay/usr/bin/dpkg-query"
chmod 755 "$STAGE/overlay/usr/bin/dpkg-query"
"""
(src / "tools/userspace.sh").write_text(us)

# 3.3 Update root.sh to divert dpkg-query and include new binaries in root.tar
rs = (src / "tools/root.sh").read_text()
old_div = 'ln -sf ../local/bin/yash3 "$STAGE/overlay/usr/bin/sh"'
new_div = old_div + """
tar xOf "$BASE_TAR" usr/bin/dpkg-query > "$STAGE/overlay/usr/lib/resolute/dpkg-query.distrib"
chmod 755 "$STAGE/overlay/usr/lib/resolute/dpkg-query.distrib"
dpkg-divert --admindir "$STAGE/overlay/var/lib/dpkg" --local --add --no-rename \\
    --divert /usr/lib/resolute/dpkg-query.distrib /usr/bin/dpkg-query
"""
assert old_div in rs
rs = rs.replace(old_div, new_div)
rs = rs.replace(
    "usr/bin/dpkg-deb usr/lib/resolute",
    "usr/bin/dpkg-deb usr/bin/dpkg-query usr/lib/resolute usr/local/sbin/resolute-rescue usr/local/bin/resolute-corebox",
)
old_mke2fs = '-d "$STAGE/root.tar" "$STAGE/root.ext2"'
new_mke2fs = '-d "$STAGE/rootfs" "$STAGE/root.ext2"'
assert old_mke2fs in rs
rs = rs.replace(
    'mke2fs -q -F',
    'mkdir -p "$STAGE/rootfs"\ntar --numeric-owner --unlink-first -xpf "$STAGE/root.tar" -C "$STAGE/rootfs"\nmke2fs -q -F',
)
rs = rs.replace(old_mke2fs, new_mke2fs)
(src / "tools/root.sh").write_text(rs)

# 3.4 Update build-packages.py to package our full resolute-dpkg into resolute-dpkg-version
bp = (src / "tools/build-packages.py").read_text()
old_pkg = """    subprocess.run(["rustc","--edition","2021","--target","x86_64-unknown-linux-musl",
        "-C","opt-level=s","-C","lto=fat","-C","panic=abort","-C","strip=symbols",
        BASE/"src/pkg-version/main.rs","-o",front/"usr/bin/dpkg"],check=True)"""
new_pkg = f"""    shutil.copy2("{udir}/resolute-dpkg", front/"usr/bin/dpkg")
    (front/"usr/bin/dpkg").chmod(0o755)
    (front/"usr/local/bin").mkdir(parents=True, exist_ok=True)
    (front/"usr/local/bin/resolute-dpkg").symlink_to("/usr/bin/dpkg")"""
assert old_pkg in bp
bp = bp.replace(old_pkg, new_pkg)
(src / "tools/build-packages.py").write_text(bp)

# 3.5 Patch rebuild.sh: reuse local hello deb, keep proxy only for download/cargo, unset before QEMU NAT
rb = (src / "rebuild.sh").read_text()
rb = rb.replace(
    "fetch 'https://archive.ubuntu.com/ubuntu/pool/main/h/hello/hello_2.10-5build1_amd64.deb' \"$HELLO_DEB\"",
    f"cp \"{root}/05-验收输入/hello_2.10-5build1_amd64.deb\" \"$HELLO_DEB\"",
)
rb = rb.replace(
    "python3 -B tools/install-packages.py",
    "unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY\npython3 -B tools/install-packages.py",
)
(src / "rebuild.sh").write_text(rb)
PY

echo "=== 4. Run full v0.9 rebuild inside /tmp/v09-work/build ==="
export http_proxy=http://host.docker.internal:27897
export https_proxy=http://host.docker.internal:27897
export no_proxy=127.0.0.1,localhost,10.0.2.2
(cd "$SRC" && sh rebuild.sh "$WORK/build")

echo "=== 5. Verify vDSO symbols (no global_asm!) ==="
readelf -Ws "$WORK/build/deps/linux_vdso/vdso_x86_64.so" | tee "$EV/vdso-symbols.log"

echo "=== 6. Assemble deliverable resolute-v09-x86_64 ==="
cp "$WORK/build/image/resolute-rust.qcow2" "$OUT/"
cp "$WORK/build/image/resolute-kernel" "$OUT/"
cp "$WORK/build/image/BOOTX64.EFI" "$OUT/"
cp "$WORK/build/deps/linux_vdso/vdso_x86_64.so" "$OUT/"
cp "$K/bios.bin" "$OUT/"
cp "$SRC/start-linux.sh" "$OUT/"
cp -R "$SRC/firmware" "$OUT/firmware"
cp "$WORK/build/image/BOOTX64.EFI" "$OUT/firmware/BOOTX64.EFI"
cp -R "$SRC/checks" "$OUT/checks"
mkdir -p "$OUT/kernel/vdso" "$OUT/userspace/packages"
cp "$WORK/build/deps/linux_vdso/vdso_x86_64.so" "$OUT/kernel/vdso/"
cp "$WORK/build/image/packages/"*.deb "$OUT/userspace/packages/"

echo "=== 7. Run acceptance suite (14 tests + uefi + stack-allocation + pkg-parity) ==="
unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY
python3 -Bu "$OUT/checks/acceptance.py" all \
    --dpkg "$ROOT/05-验收输入/dpkg_1.23.7ubuntu1_amd64.deb" \
    --hello-deb "$ROOT/05-验收输入/hello_2.10-5build1_amd64.deb" | tee "$EV/v09-acceptance.log"
python3 -B "$OUT/checks/uefi-integrity.py" | tee "$EV/v09-uefi-integrity.log"
sh "$SRC/checks/stack-allocation/test.sh" "$WORK/build" | tee "$EV/v09-stack-allocation.log"

mkdir -p "$WORK/parity/stock" "$WORK/parity/rust" /usr/lib/resolute
ln -sf /usr/bin/dpkg /usr/lib/resolute/dpkg.distrib
tar xzf "$WORK/build/ubuntu-base-26.04-base-amd64.tar.gz" -C "$WORK/parity/stock" usr/lib/x86_64-linux-gnu/libdebconfclient.so.0.0.0
dpkg-deb -x "$OUT/userspace/packages/libdebconfclient0_0.280ubuntu1+resolute1_amd64.deb" "$WORK/parity/rust"
(cd "$SRC" && python3 -B checks/pkg-parity.py "$U/resolute-dpkg" \
    "$WORK/parity/stock/usr/lib/x86_64-linux-gnu/libdebconfclient.so.0.0.0" \
    "$WORK/parity/rust/usr/lib/x86_64-linux-gnu/libdebconfclient.so.0.0.0") | tee "$EV/v09-pkg-parity.log"

echo "=== 8. Clean up /tmp/v09-work ==="
rm -rf "$WORK"
echo "STAGE 2 + STAGE 3 FULL BUILD & ACCEPTANCE PASSED"
