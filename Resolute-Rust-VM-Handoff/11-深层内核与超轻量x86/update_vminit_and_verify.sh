#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C
export PATH="/opt/cargo/bin:$PATH"
export RUSTUP_HOME=/opt/rustup
export CARGO_HOME=/opt/cargo
export RUSTUP_TOOLCHAIN=nightly-2026-07-21
unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY

ROOT=/work
DIST=$ROOT/resolute-v09-x86_64
VMINIT=$ROOT/"12-Rust包管理与用户态/bin/vm-init"
EV=$ROOT/"11-深层内核与超轻量x86/evidence"

echo "=== 1. Rebuild vm-init and re-run Stage 3 smoke tests ==="
sh "$ROOT/12-Rust包管理与用户态/build_and_test.sh"

echo "=== 2. Atomically update /usr/local/sbin/vm-init inside resolute-v09-x86_64/resolute-rust.qcow2 ==="
python3 - "$DIST" "$VMINIT" <<'PY'
import hashlib, os, shutil, subprocess, sys, tempfile
from pathlib import Path

dist = Path(sys.argv[1]).resolve()
vminit = Path(sys.argv[2]).resolve()
sys.path.insert(0, str(dist / "checks"))
from acceptance import boot, http

digest = hashlib.sha256(vminit.read_bytes()).hexdigest()
disk = dist / "resolute-rust.qcow2"
with tempfile.TemporaryDirectory(dir="/tmp", prefix="vm-init-upd-") as td:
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
    shutil.copy2(vminit, pub / "vm-init")
    with http(pub) as url, boot(vm, ram=64, network="nat") as g:
        g.run(f"/usr/lib/apt/apt-helper download-file {url}/vm-init /tmp/vm-init.new SHA256:{digest}")
        g.run("chmod 0755 /tmp/vm-init.new && mv /tmp/vm-init.new /usr/local/sbin/vm-init && sync")
        g.run(f'printf "%s  /usr/local/sbin/vm-init\\n" {digest} | sha256sum -c -', "/usr/local/sbin/vm-init: OK")
        g.run("vm-status", "Asterinas 0.19.0 / Resolute VM v0.9")
    subprocess.run(["qemu-img", "convert", "-c", "-f", "qcow2", "-O", "qcow2", str(img), str(vm / "final.qcow2")], check=True)
    subprocess.run(["qemu-img", "check", "-q", str(vm / "final.qcow2")], check=True)
    shutil.copy2(vm / "final.qcow2", disk)
print("Updated /usr/local/sbin/vm-init inside", disk, "sha256", digest)
PY

echo "=== 3. Re-run affected checks/acceptance.py cases + uefi-integrity.py ==="
(
    for c in minimal supervision recovery kernel_abi; do
        python3 -Bu "$DIST/checks/acceptance.py" "$c"
    done
    python3 -B "$DIST/checks/uefi-integrity.py"
) | tee "$EV/v09-vminit-regression.log"

echo "=== 4. Run verify_rust_board.py (48 / 32 / 24 MiB + 20 MiB probe) ==="
python3 -Bu "$ROOT/11-深层内核与超轻量x86/verify_rust_board.py" --dist "$DIST" --evidence "$EV"
cat "$EV/rust-board-summary.log"
