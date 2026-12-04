#!/usr/bin/env bash
set -euo pipefail
umask 022
export LC_ALL=C
export PATH="/opt/cargo/bin:$PATH"
export RUSTUP_HOME="${RUSTUP_HOME:-/opt/rustup}"
export CARGO_HOME="${CARGO_HOME:-/opt/cargo}"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-nightly-2026-07-21}"

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
K=$ROOT/"11-深层内核与超轻量x86"
if [[ "${1:-}" == --ux-overlay ]]; then
    shift
    exec bash "$ROOT/15-生产级可用性-x86_64/build_ubuntu.sh" "$@"
fi
DEST=${1:-"$ROOT/resolute-ubuntu-x86_64"}
if [[ -e "$DEST" || -L "$DEST" ]]; then
    printf 'Build destination already exists: %s\n' "$DEST" >&2
    exit 2
fi
EV=${RESOLUTE_BUILD_EVIDENCE:-"$ROOT/14-Rust核心系统重写/evidence"}
WORK=$(mktemp -d)
trap 'rm -rf -- "$WORK"' EXIT
OUT="$WORK/distribution"
U="$WORK/bin"
V10="$U"
mkdir -p "$OUT" "$EV"

RESOLUTE_CARGO_TARGET_DIR="${RESOLUTE_CARGO_TARGET_DIR:-"$WORK/tool-target"}" \
    bash "$ROOT/14-Rust核心系统重写/build_package_tools.sh" compat "$U"

echo "=== 1. Unpack v0.7 source tree and stage all x86 kernel patches ==="
SRC="$WORK/src"
sh "$K/prepare_x86_source.sh" "$SRC"
cp -R "$ROOT/06-独立构建试验/checks/." "$SRC/checks/"

echo "=== 3. Integrate v1.0 Rust userspace, crypto, sysbox, tar, apt & prune redundant C bloat ==="
python3 - "$SRC" "$U" "$V10" "$ROOT" <<'PY'
import os
from pathlib import Path
import sys

src, udir, v10dir, root = map(Path, sys.argv[1:])

# 3.1 Replace build-init.sh with upgraded vm-init
(src / "tools/build-init.sh").write_text(f"""#!/usr/bin/env bash
set -euo pipefail
mkdir -p "$(dirname "$1")"
cp "{udir}/vm-init" "$1"
chmod 755 "$1"
""")

# 3.2 Update userspace.sh to install all Rust binaries
us = (src / "tools/userspace.sh").read_text()
us += f"""
cp "{udir}/resolute-rescue" "$STAGE/overlay/usr/local/sbin/resolute-rescue"
chmod 755 "$STAGE/overlay/usr/local/sbin/resolute-rescue"
cp "{udir}/resolute-corebox" "$STAGE/overlay/usr/local/bin/resolute-corebox"
chmod 755 "$STAGE/overlay/usr/local/bin/resolute-corebox"
cp "{udir}/resolute-dpkg-query" "$STAGE/overlay/usr/bin/dpkg-query"
chmod 755 "$STAGE/overlay/usr/bin/dpkg-query"
cp "{v10dir}/resolute-sysbox" "$STAGE/overlay/usr/local/bin/resolute-sysbox"
chmod 755 "$STAGE/overlay/usr/local/bin/resolute-sysbox"
cp "{v10dir}/resolute-gpgv" "$STAGE/overlay/usr/bin/gpgv"
chmod 755 "$STAGE/overlay/usr/bin/gpgv"
cp "{v10dir}/resolute-apt" "$STAGE/overlay/usr/local/bin/resolute-apt"
chmod 755 "$STAGE/overlay/usr/local/bin/resolute-apt"
mkdir -p "$STAGE/overlay/usr/lib/resolute"
install -m 0755 "{v10dir}/resolute-https" "$STAGE/overlay/usr/lib/resolute/resolute-https"
cp "{v10dir}/resolute-tar" "$STAGE/overlay/usr/bin/tar"
chmod 755 "$STAGE/overlay/usr/bin/tar"
ln -sf resolute-apt "$STAGE/overlay/usr/local/bin/resolute-apt-get"
ln -sf resolute-apt "$STAGE/overlay/usr/local/bin/resolute-apt-cache"
ln -sf resolute-apt "$STAGE/overlay/usr/local/bin/resolute-apt-helper"
"""
(src / "tools/userspace.sh").write_text(us)

# 3.3 Update root.sh: divert dpkg-query/gpgv/dpkg-divert, replace C utilities with symlinks to resolute-sysbox, prune redundant C bloat
rs = (src / "tools/root.sh").read_text()
old_div = 'ln -sf ../local/bin/yash3 "$STAGE/overlay/usr/bin/sh"'
new_div = old_div + """
tar xOf "$BASE_TAR" usr/bin/dpkg-query > "$STAGE/overlay/usr/lib/resolute/dpkg-query.distrib"
chmod 755 "$STAGE/overlay/usr/lib/resolute/dpkg-query.distrib"
dpkg-divert --admindir "$STAGE/overlay/var/lib/dpkg" --local --add --no-rename \\
    --divert /usr/lib/resolute/dpkg-query.distrib /usr/bin/dpkg-query

tar xOf "$BASE_TAR" usr/bin/gpgv > "$STAGE/overlay/usr/lib/resolute/gpgv.distrib"
chmod 755 "$STAGE/overlay/usr/lib/resolute/gpgv.distrib"
dpkg-divert --admindir "$STAGE/overlay/var/lib/dpkg" --local --add --no-rename \\
    --divert /usr/lib/resolute/gpgv.distrib /usr/bin/gpgv

tar xOf "$BASE_TAR" usr/bin/dpkg-divert > "$STAGE/overlay/usr/lib/resolute/dpkg-divert.distrib"
chmod 755 "$STAGE/overlay/usr/lib/resolute/dpkg-divert.distrib"
dpkg-divert --admindir "$STAGE/overlay/var/lib/dpkg" --local --add --no-rename \\
    --divert /usr/lib/resolute/dpkg-divert.distrib /usr/bin/dpkg-divert

for app in grep egrep fgrep sed find xargs diff cmp gzip gunzip zcat ps pgrep pkill free uptime vmstat mount umount hostname which run-parts ischroot tempfile clear setpriv dpkg-divert; do
    ln -sf ../local/bin/resolute-sysbox "$STAGE/overlay/usr/bin/$app"
done
mkdir -p "$STAGE/overlay/usr/sbin"
ln -sf ../local/bin/resolute-sysbox "$STAGE/overlay/usr/sbin/nologin"
"""
assert old_div in rs
rs = rs.replace(old_div, new_div)
old_pack = '''gzip -dc "$BASE_TAR" > "$STAGE/root.tar"
tar --owner=0 --group=0 -rf "$STAGE/root.tar" -C "$STAGE/overlay" etc/apt/apt.conf.d/70debconf etc/apt/apt.conf.d/95resolute etc/resolv.conf etc/passwd etc/shells etc/resolute-shellrc usr/bin/sh usr/bin/sh.distrib usr/bin/dpkg-deb usr/lib/resolute var/lib/dpkg/diversions usr/local/bin/yash3 usr/local/sbin/vm-init usr/local/bin/vm-status var/cache/apt/archives/hello_2.10-5build1_amd64.deb
truncate -s 2G "$STAGE/root.ext2"
mke2fs -q -F -t ext2 -b 4096 -I 256 -m 0 -O none,filetype,sparse_super,large_file -L RESOLUTE -d "$STAGE/root.tar" "$STAGE/root.ext2"'''
new_pack = '''mkdir -p "$STAGE/rootfs"
tar --numeric-owner -xpf "$BASE_TAR" -C "$STAGE/rootfs"
cp -a --remove-destination "$STAGE/overlay/." "$STAGE/rootfs/"
chown -hR 0:0 "$STAGE/rootfs/etc/apt" "$STAGE/rootfs/etc/resolv.conf" "$STAGE/rootfs/etc/passwd" "$STAGE/rootfs/etc/shells" "$STAGE/rootfs/etc/resolute-shellrc" "$STAGE/rootfs/usr/bin" "$STAGE/rootfs/usr/sbin" "$STAGE/rootfs/usr/lib/resolute" "$STAGE/rootfs/usr/local" "$STAGE/rootfs/var/lib/dpkg" "$STAGE/rootfs/var/cache/apt"
rm -f "$STAGE/rootfs/usr/bin/gnu"*
python3 - "$STAGE/rootfs" <<'FIX_GNU'
import os, sys
from pathlib import Path
rf = Path(sys.argv[1])
corebox = {"cat","chmod","cp","echo","env","false","head","ln","ls","mkdir","mv","printf","ps","pwd","rm","sync","tail","test","true","uname","wc"}
for p in (rf / "usr/bin").iterdir():
    if p.is_symlink():
        tgt = os.readlink(p)
        if tgt.startswith("gnu"):
            name = p.name
            if name in corebox:
                p.unlink()
                p.symlink_to("../local/bin/resolute-corebox")
            elif (rf / "usr/lib/cargo/bin/coreutils" / name).exists():
                p.unlink()
                p.symlink_to(f"../lib/cargo/bin/coreutils/{name}")
FIX_GNU
rm -f "$STAGE/rootfs/usr/lib/x86_64-linux-gnu/gconv/"*.so
for dead in localedef zic iconvconfig debugfs resize2fs e2image dumpe2fs badblocks sdiff diff3 rmt-tar scriptlive scriptreplay wall top watch pmap lsblk lscpu zramctl partx lsipc clear_console tic infocmp toe tabs tset; do
    rm -f "$STAGE/rootfs/usr/bin/$dead" "$STAGE/rootfs/usr/sbin/$dead"
done
truncate -s 2G "$STAGE/root.ext2"
mke2fs -q -F -t ext2 -b 4096 -I 256 -m 0 -O none,filetype,sparse_super,large_file -L RESOLUTE -d "$STAGE/rootfs" "$STAGE/root.ext2"'''
assert old_pack in rs, "old_pack not found in root.sh"
if os.environ.get("RESOLUTE_RUST_APT_DEFAULT") == "1":
    start = new_pack.index('rm -f "$STAGE/rootfs/usr/bin/gnu"*')
    end = new_pack.index('truncate -s 2G "$STAGE/root.ext2"', start)
    new_pack = (new_pack[:start]
                + f'python3 "{root}/14-Rust核心系统重写/stage_rust_apt.py" "$STAGE/rootfs"\n'
                + new_pack[end:])
    launcher = src / "start-linux.sh"
    launcher.write_text(launcher.read_text().replace('${VM_NET:-off}', '${VM_NET:-nat}'))
rs = rs.replace(old_pack, new_pack)
(src / "tools/root.sh").write_text(rs)

# 3.4 Package default-ON resolute-dpkg into resolute-dpkg-version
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

# 3.5 Patch rebuild.sh: reuse local hello deb, unset proxy before QEMU NAT
rb = (src / "rebuild.sh").read_text()
rb = rb.replace(
    "fetch 'https://cdimage.ubuntu.com/ubuntu-base/releases/26.04/release/ubuntu-base-26.04-base-amd64.tar.gz' \"$BASE_TAR\"",
    'if [ -n "${RESOLUTE_UBUNTU_BASE:-}" ]; then cp "$RESOLUTE_UBUNTU_BASE" "$BASE_TAR";\n'
    'else curl --fail --location --connect-timeout 8 --max-time 30 '
    'https://cdimage.ubuntu.com/ubuntu-base/releases/26.04/release/ubuntu-base-26.04-base-amd64.tar.gz -o "$BASE_TAR"; fi',
)
rb = rb.replace(
    "fetch 'https://archive.ubuntu.com/ubuntu/pool/main/h/hello/hello_2.10-5build1_amd64.deb' \"$HELLO_DEB\"",
    f"cp \"{root}/05-验收输入/hello_2.10-5build1_amd64.deb\" \"$HELLO_DEB\"",
)
rb = rb.replace(
    "python3 -B tools/install-packages.py",
    "unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY\npython3 -B tools/install-packages.py",
)
(src / "rebuild.sh").write_text(rb)

# Provision the bundled XZ archives before the micro-memory gates. At this
# point the Rust dpkg wrapper has yet to be installed in the base image.
provision = src / "tools/install-packages.py"
provision.write_text(provision.read_text().replace(
    'boot(vm,network="nat")', 'boot(vm,ram=64,network="nat")', 1,
))

# Capture failed provisioning boots without changing the published acceptance suite.
acceptance = src / "checks/acceptance.py"
suite = acceptance.read_text()
acceptance.write_text(suite.replace(
    "        except BaseException:\n            self.p.close(force=True)",
    "        except BaseException:\n            print(self.p.before[-16000:], flush=True)\n"
    "            self.p.close(force=True)",
    1,
))
PY

echo "=== 4. Rebuild compatibility image ==="
(cd "$SRC" && sh rebuild.sh "$WORK/build")

echo "=== 5. Verify vDSO symbols & Multiboot headers ==="
readelf -Ws "$WORK/build/deps/linux_vdso/vdso_x86_64.so" > "$EV/v10-vdso-symbols.log"
readelf -S "$WORK/build/asterinas/target/x86_64-unknown-none/release/resolute-boot" | grep -E "multiboot" | tee "$EV/v10-multiboot-sections.log"

echo "=== 6. Assemble deliverable resolute-v10-x86_64 ==="
cp "$WORK/build/image/resolute-rust.qcow2" "$OUT/"
cp "$WORK/build/image/resolute-kernel" "$OUT/"
cp "$WORK/build/image/BOOTX64.EFI" "$OUT/"
cp "$WORK/build/deps/linux_vdso/vdso_x86_64.so" "$OUT/"
cp "$K/bios.bin" "$OUT/"
cp "$SRC/start-linux.sh" "$OUT/"
cp -R "$SRC/firmware" "$OUT/firmware"
cp "$WORK/build/image/BOOTX64.EFI" "$OUT/firmware/BOOTX64.EFI"
cp -R "$SRC/checks" "$OUT/checks"
unzip -p "$ROOT/Resolute-Rust-VM-0.7.zip" checks/acceptance.py > "$OUT/checks/acceptance.py"
if [[ "${RESOLUTE_RUST_APT_DEFAULT:-0}" == 1 ]]; then
    patch --batch -d "$OUT" -p1 < "$ROOT/14-Rust核心系统重写/rust-apt-acceptance.patch"
    cp "$ROOT/14-Rust核心系统重写/rust-apt-acceptance.patch" "$EV/acceptance-diff.patch"
fi
mkdir -p "$OUT/kernel/vdso" "$OUT/userspace/packages"
cp "$WORK/build/deps/linux_vdso/vdso_x86_64.so" "$OUT/kernel/vdso/"
cp "$WORK/build/image/packages/"*.deb "$OUT/userspace/packages/"
(
    cd "$U"
    sha256sum -- ./*
) > "$OUT/SHA256SUMS-RUST-BUILD"

echo "=== 7. Run full 14-scenario acceptance suite + UEFI + stack + pkg-parity + 48/32/24 MiB ==="
unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY
python3 -Bu "$OUT/checks/acceptance.py" all \
    --dpkg "$ROOT/05-验收输入/dpkg_1.23.7ubuntu1_amd64.deb" \
    --hello-deb "$ROOT/05-验收输入/hello_2.10-5build1_amd64.deb" | tee "$EV/v10-acceptance.log"
python3 -B "$OUT/checks/uefi-integrity.py" | tee "$EV/v10-uefi-integrity.log"
sh "$SRC/checks/stack-allocation/test.sh" "$WORK/build" | tee "$EV/v10-stack-allocation.log"
mkdir -p "$WORK/parity/stock" "$WORK/parity/rust"
tar xzf "$WORK/build/ubuntu-base-26.04-base-amd64.tar.gz" -C "$WORK/parity/stock" usr/lib/x86_64-linux-gnu/libdebconfclient.so.0.0.0
dpkg-deb -x "$OUT/userspace/packages/libdebconfclient0_0.280ubuntu1+resolute1_amd64.deb" "$WORK/parity/rust"
(cd "$SRC" && python3 -B checks/pkg-parity.py "$U/resolute-dpkg" \
    "$WORK/parity/stock/usr/lib/x86_64-linux-gnu/libdebconfclient.so.0.0.0" \
    "$WORK/parity/rust/usr/lib/x86_64-linux-gnu/libdebconfclient.so.0.0.0") | tee "$EV/v10-pkg-parity.log"
python3 -Bu "$K/verify_rust_board.py" --dist "$OUT" --evidence "$EV"

mv -T --no-clobber "$OUT" "$DEST"
test ! -e "$OUT"
echo "X86-64 UBUNTU-COMPATIBLE BUILD & VERIFICATION PASSED: $DEST"
