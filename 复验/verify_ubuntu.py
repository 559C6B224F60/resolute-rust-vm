"""Exercise the original Ubuntu archive metadata and dependency packages in QEMU."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import os
import runpy
import subprocess
import struct
import tempfile
import threading

import pexpect

suite_dir = Path(__file__).resolve().parent
bundled_root = suite_dir.parent / "Resolute-Rust-VM-Handoff"
root = Path(os.environ.get("RESOLUTE_QA_ROOT", bundled_root if bundled_root.is_dir() else "/work"))
new_dist = root / "resolute-ubuntu-x86_64"
dist = Path(os.environ.get("RESOLUTE_QA_DIST", new_dist if new_dist.is_dir() else root / "resolute-v10-x86_64"))
mirror = Path(os.environ.get("RESOLUTE_QA_MIRROR", suite_dir / "ubuntu-mirror"))
evidence = Path(os.environ.get("RESOLUTE_QA_EVIDENCE", suite_dir))
for k in ("http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"):
    os.environ.pop(k, None)
run_cmd = runpy.run_path(str(next(root.glob("14-*/verify_pure_rust_apt.py"))))["run_cmd"]
app = os.environ.get("RESOLUTE_QA_APT", "/usr/bin/apt-get")
cache = os.environ.get("RESOLUTE_QA_APT_CACHE", "/usr/bin/apt-cache")
memory = os.environ.get("RESOLUTE_QA_RAM", "64")


def guest(overlay):
    cmd = [
        "qemu-system-x86_64", "-machine", "q35", "-accel", "tcg", "-cpu", "max", "-smp", "1",
        "-m", memory, "-nodefaults", "-no-reboot", "-display", "none", "-device", "VGA",
        "-monitor", "none", "-serial", "stdio",
        "-kernel", str(dist / "resolute-kernel"),
        "-append", "earlycon loglevel=3 console=ttyS0 root=/dev/vda2 rootfstype=ext2 rw init=/usr/local/sbin/vm-init",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=4",
        "-drive", f"if=none,id=root,format=qcow2,file={overlay}",
        "-device", "virtio-blk-pci,drive=root,disable-legacy=on,queue-size=64,num-queues=1",
        "-device", "virtio-rng-pci,disable-legacy=on",
        "-device", "virtio-serial-pci,disable-legacy=on", "-chardev", "null,id=quiet",
        "-device", "virtconsole,chardev=quiet",
        "-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0,disable-legacy=on",
    ]
    p = pexpect.spawn(cmd[0], cmd[1:], encoding="utf-8", timeout=110, echo=False)
    evidence.mkdir(parents=True, exist_ok=True)
    p.logfile_read = (evidence / f"ubuntu-{memory}MiB-serial.log").open("a", buffering=1)
    p.expect(r"resolute(?:-recovery)?# ")
    return p

def shutdown(p):
    p.sendline("exit")
    p.expect(pexpect.EOF)
    p.close()
    assert p.exitstatus == 33, p.exitstatus
    p.logfile_read.close()

def verify_archive(p, uri):
    conf = "-o Dir::Etc::sourcelist=/tmp/ubuntu.sources -o Dir::Etc::sourceparts=-"
    passwd = "base-passwd_3.6.8_amd64.deb"
    passwd_hash = "226c75127e46de2bbd8a329ac7e55781ede395ab8a9be0f269250b24c81b9c36"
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
                    str(dist / "resolute-rust.qcow2"), str(disk)], check=True)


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
    raw, fs = scratch / "verify.raw", scratch / "verify.ext2"
    subprocess.run(["qemu-img", "convert", "-O", "raw", str(disk), str(raw)], check=True)
    with raw.open("rb") as stream:
        stream.seek(1024 + 128 + 32)
        first, last = struct.unpack("<QQ", stream.read(16))
    subprocess.run(["dd", f"if={raw}", f"of={fs}", "bs=4M", "iflag=skip_bytes,count_bytes",
                    f"skip={first*512}", f"count={(last-first+1)*512}",
                    "conv=sparse", "status=none"], check=True)
    subprocess.run(["e2fsck", "-fn", str(fs)], check=True)


def main():
    handler = partial(SimpleHTTPRequestHandler, directory=mirror)
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server, tempfile.TemporaryDirectory() as temp:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        scratch = Path(temp)
        disk = scratch / "verify.qcow2"
        create_overlay(disk)
        uri = ("https://archive.ubuntu.com/ubuntu" if os.environ.get("RESOLUTE_QA_LIVE") == "1"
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
