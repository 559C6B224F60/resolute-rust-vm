#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C
export PATH="/opt/cargo/bin:$PATH"
export RUSTUP_HOME=/opt/rustup
export CARGO_HOME=/opt/cargo
export RUSTUP_TOOLCHAIN=nightly-2026-07-21
unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY

ROOT=/work
V09=$ROOT/resolute-v09-x86_64
U=$ROOT/"12-Rust包管理与用户态"
K=$ROOT/"11-深层内核与超轻量x86"
A=$ROOT/"13-ARM64内核与EL0用户态"

echo "=== STEP 2.1: Rebuild & test Stage 3 binaries (with Red-Team fixes) ==="
sh "$U/build_and_test.sh"

echo "=== STEP 2.2: Repack resolute-dpkg-version_0.5_amd64.deb & update resolute-v09-x86_64 ==="
TMP=/tmp/reverify-v09
rm -rf "$TMP"
mkdir -p "$TMP/deb"
DEB="$V09/userspace/packages/resolute-dpkg-version_0.5_amd64.deb"
dpkg-deb -R "$DEB" "$TMP/deb"
cp "$U/bin/resolute-dpkg" "$TMP/deb/usr/bin/dpkg"
chmod 0755 "$TMP/deb/usr/bin/dpkg"
(cd "$TMP/deb" && find usr -type f ! -xtype l | sort | xargs md5sum > DEBIAN/md5sums)
SOURCE_DATE_EPOCH=1777507200 dpkg-deb --root-owner-group -Zxz --build "$TMP/deb" "$DEB" >/dev/null

python3 - "$V09" "$DEB" <<'PY'
import hashlib, shutil, struct, subprocess, sys, tempfile
from pathlib import Path

dist, deb = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
sys.path.insert(0, str(dist / "checks"))
from acceptance import boot, http

digest = hashlib.sha256(deb.read_bytes()).hexdigest()
disk = dist / "resolute-rust.qcow2"
with tempfile.TemporaryDirectory(dir="/tmp", prefix="upd-dpkg-") as td:
    vm = Path(td)
    for item in ("start-linux.sh", "resolute-kernel", "firmware"):
        (vm / item).symlink_to(dist / item)
    img = vm / "resolute-rust.qcow2"
    subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2", "-b", str(disk), str(img)], check=True)
    wrapper = vm / "qa-qemu"
    wrapper.write_text('#!/bin/sh\nexec "$QA_QEMU" -pidfile "$QA_PID" "$@"\n')
    wrapper.chmod(0o755)
    pub = vm / "pub"
    pub.mkdir()
    shutil.copy2(deb, pub / deb.name)
    with http(pub) as url, boot(vm, ram=64, network="nat") as g:
        g.run(f"/usr/lib/apt/apt-helper download-file {url}/{deb.name} /tmp/v.deb SHA256:{digest}")
        g.run("RESOLUTE_PURE_DPKG=1 dpkg -i /tmp/v.deb && rm /tmp/v.deb && test -z \"$(dpkg -V resolute-dpkg-version)\"")
        g.run("sync")
    # Offline e2fsck check on updated image before replacing base disk
    raw = vm / "disk.raw"
    subprocess.run(["qemu-img", "convert", "-f", "qcow2", "-O", "raw", str(img), str(raw)], check=True)
    with raw.open("rb") as f:
        f.seek(1024 + 128 + 32)
        first, last = struct.unpack("<QQ", f.read(16))
    p2 = vm / "p2.ext2"
    subprocess.run(["dd", f"if={raw}", f"of={p2}", "bs=512", f"skip={first}", f"count={last-first+1}", "conv=sparse", "status=none"], check=True)
    raw.unlink(missing_ok=True)
    subprocess.run(["e2fsck", "-fn", str(p2)], check=True)
    p2.unlink(missing_ok=True)
    subprocess.run(["qemu-img", "convert", "-c", "-f", "qcow2", "-O", "qcow2", str(img), str(vm / "final.qcow2")], check=True)
    subprocess.run(["qemu-img", "check", "-q", str(vm / "final.qcow2")], check=True)
    shutil.copy2(vm / "final.qcow2", disk)
print("Updated resolute-v09-x86_64 with hardened resolute-dpkg + e2fsck clean")
PY

for c in package_runtime remove_reinstall minimal; do
    python3 -Bu "$V09/checks/acceptance.py" "$c"
done | tee "$K/evidence/v09-post-redteam-acceptance.log"

python3 -Bu "$K/verify_rust_board.py" --dist "$V09" --evidence "$K/evidence"

echo "=== STEP 2.3: Rebuild & re-verify 100% Pure-Rust x86-64 micro-image (0x200000 kernel preserved) ==="
bash "$U/build_pure_rust_vm.sh"
python3 -Bu "$U/verify_pure_rust_vm.py" --dist "$ROOT/resolute-pure-rust-x86_64" --evidence "$U/evidence"

echo "=== STEP 2.4: Rebuild & re-verify Stage 4 ARM64 EL1->EL0 ==="
bash "$A/build_and_verify.sh"
cp "$A/build/resolute-arm64-v02.rom" "$A/build/rootfs.ext2" "$A/build/layout.json" "$ROOT/resolute-v09-arm64/"

rm -rf "$TMP"
echo "ALL POST-RED-TEAM REBUILDS & RE-VERIFICATIONS PASSED"
