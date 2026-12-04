"""Exercise the original Ubuntu archive metadata and dependency packages in QEMU."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import os
import runpy
import subprocess
import tempfile
import time
import threading

import pexpect

suite_dir = Path(__file__).resolve().parent
bundled_root = suite_dir.parents[1] / "Resolute-Rust-VM-Handoff"
root = Path(os.environ.get("RESOLUTE_QA_ROOT", bundled_root if bundled_root.is_dir() else "/work"))
new_dist = root / "resolute-ubuntu-arm64"
dist = Path(os.environ.get("RESOLUTE_QA_DIST", new_dist))
mirror = Path(os.environ.get("RESOLUTE_QA_MIRROR", suite_dir.parent / "ubuntu-arm64-mirror"))
evidence = Path(os.environ.get("RESOLUTE_QA_EVIDENCE", suite_dir))
for k in ("http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"):
    os.environ.pop(k, None)
run_cmd = runpy.run_path(str(next(root.glob("14-*/verify_pure_rust_apt.py"))))["run_cmd"]
app = os.environ.get("RESOLUTE_QA_APT", "/usr/bin/apt-get")
cache = os.environ.get("RESOLUTE_QA_APT_CACHE", "/usr/bin/apt-cache")
memory = os.environ.get("RESOLUTE_QA_RAM", "64")
cpu = os.environ.get("RESOLUTE_QA_CPU", "cortex-a72")


def guest(overlay):
    evidence.mkdir(parents=True, exist_ok=True)
    early = evidence / f"kernel-arm64-{memory}MiB.log"
    cmd = [
        "qemu-system-aarch64", "-machine", "virt-10.0,gic-version=3", "-accel", "tcg",
        "-cpu", cpu, "-rtc", "base=utc", "-smp", "1", "-m", f"{memory}M",
        "-nodefaults", "-no-user-config", "-no-reboot", "-display", "none", "-monitor", "none",
        "-serial", f"file:{early}", "-device", "virtio-serial-device",
        "-chardev", "stdio,id=guest,signal=off", "-device", "virtconsole,chardev=guest",
        "-kernel", str(dist / "resolute-arm64-kernel"),
        "-append", "earlycon loglevel=3 console=hvc0 root=/dev/vda rootfstype=ext2 rw init=/usr/local/sbin/vm-init",
        "-global", "virtio-mmio.force-legacy=false",
        "-drive", f"if=none,id=root,format=qcow2,file={overlay}", "-device", "virtio-blk-device,drive=root",
        "-netdev", "user,id=net0", "-device", "virtio-net-device,netdev=net0",
        "-device", "virtio-rng-device",
    ]
    start = time.monotonic()
    p = pexpect.spawn(cmd[0], cmd[1:], encoding="utf-8", timeout=180, echo=False)
    evidence.mkdir(parents=True, exist_ok=True)
    p.logfile_read = (evidence / f"ubuntu-{memory}MiB-serial.log").open("a", buffering=1)
    p.expect(r"resolute(?:-recovery)?# ")
    print(f"ARM64 boot: {time.monotonic() - start:.2f}s at {memory} MiB", flush=True)
    return p

def shutdown(p):
    p.sendline("exit")
    p.expect(pexpect.EOF)
    p.close()
    assert p.exitstatus == 0, p.exitstatus
    p.logfile_read.close()

def verify_archive(p, uri):
    conf = "-o Dir::Etc::sourcelist=/tmp/ubuntu.sources -o Dir::Etc::sourceparts=-"
    passwd = "base-passwd_3.6.8_arm64.deb"
    passwd_hash = "c339cecc1657dbfb18c6bd561d4be786c82a07607af7787e334ab4537951f73c"
    for cmd, marker in [
        ("cat /etc/resolv.conf", "nameserver"),
        (f"printf 'Types: deb\\nURIs: {uri}\\nSuites: resolute\\nComponents: main universe\\nSigned-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\\n' > /tmp/ubuntu.sources", None),
        (f"{app} {conf} update", "Reading package lists... Done"),
        (f"{cache} policy tree", "Candidate: 2.3.1-1"),
        (f"{app} -s install jq", "Inst libjq1"),
        ("cat /proc/meminfo", "MemAvailable"),
        (f"{app} -y install jq tree hello", "Setting up jq"),
        ("jq --version && tree --version && hello", "Hello, world!"),
        ("cat /proc/meminfo", "MemAvailable"),
    ]:
        print(f"$ {cmd}", flush=True)
        print(run_cmd(p, cmd, 0, marker), flush=True)
    if int(memory) >= 64:
        cmd = (f"/usr/lib/apt/apt-helper download-file {uri}/pool/main/b/base-passwd/{passwd} "
               f"/tmp/{passwd} SHA256:{passwd_hash}")
        print(run_cmd(p, cmd, 0), flush=True)
        cmd = (f"export DEBIAN_FRONTEND=noninteractive; dpkg -i /tmp/{passwd} && "
               "/usr/sbin/update-passwd --dry-run && dpkg-query -W base-passwd")
        print(run_cmd(p, cmd, 0, "3.6.8"), flush=True)


def create_overlay(disk):
    subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2", "-b",
                    str(dist / "resolute-ubuntu-arm64.qcow2"), str(disk)], check=True)


def verify_reboot(disk):
    p = guest(disk)
    try:
        result = run_cmd(p, "printf '42\\n' | jq -M . && tree --version && hello", 0, "Hello, world!")
        assert "42" in result.splitlines(), result
        print(result, flush=True)
        shutdown(p)
    finally:
        p.close(force=True)


def verify_fs(disk, scratch):
    subprocess.run(["qemu-img", "check", "-q", str(disk)], check=True)
    fs = scratch / "verify.ext2"
    subprocess.run(["qemu-img", "convert", "-O", "raw", str(disk), str(fs)], check=True)
    subprocess.run(["e2fsck", "-fn", str(fs)], check=True)


def main():
    handler = partial(SimpleHTTPRequestHandler, directory=mirror)
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server, tempfile.TemporaryDirectory() as temp:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        scratch = Path(temp)
        disk = scratch / "verify.qcow2"
        create_overlay(disk)
        uri = ("https://ports.ubuntu.com/ubuntu-ports" if os.environ.get("RESOLUTE_QA_LIVE") == "1"
               else f"http://10.0.2.2:{server.server_port}")
        p = guest(disk)
        try:
            verify_archive(p, uri)
            shutdown(p)
        finally:
            p.close(force=True)
        verify_reboot(disk)
        verify_fs(disk, scratch)
        print(f"PASS {memory} MiB: official Ubuntu metadata, universe index, jq dependencies, native binaries and reboot", flush=True)


if __name__ == "__main__":
    main()
