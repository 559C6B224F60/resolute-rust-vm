#!/usr/bin/env python3
"""Verify 100% Pure-Rust zero-libc APT/OpenPGP/HTTP/sysbox/dpkg over QEMU NAT."""
from email.utils import formatdate
from functools import partial
from gzip import compress
from hashlib import sha256, sha512
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import threading

import pexpect

for k in ("http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"):
    os.environ.pop(k, None)

ROOT = Path(__file__).resolve().parents[1]
DIST = Path(os.environ.get("RESOLUTE_QA_PURE_DIST", ROOT / "resolute-pure-rust-x86_64"))
LOG = Path(os.environ.get("RESOLUTE_QA_PURE_LOG", Path(__file__).parent / "evidence/pure-rust-apt.log"))
CHECKS = ROOT / "resolute-ubuntu-x86_64/checks"
if not (CHECKS / "test_openpgp.py").is_file():
    CHECKS = ROOT / "resolute-v10-x86_64/checks"
sys.path.insert(0, str(CHECKS))
from test_openpgp import sign_fixture


class QuietHTTP(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


STREAM_SAMPLE = b"Resolute streaming tar\n" * 40000
STREAM_SHA256 = sha256(STREAM_SAMPLE).hexdigest()


def add_streaming_deb(folder: Path, sample: Path, arch: str) -> Path:
    stage = folder / "streaming"
    subprocess.run(["dpkg-deb", "-R", sample, stage], check=True)
    control = stage / "DEBIAN/control"
    control.write_text(control.read_text().replace("Package: hello-resolute", "Package: hello-stream"))
    (stage / "usr/bin/hello").unlink()
    payload = stage / "usr/share/hello-stream/data"
    payload.parent.mkdir(parents=True)
    payload.write_bytes(STREAM_SAMPLE)
    deb = folder / f"hello-stream_2.10-1_{arch}.deb"
    subprocess.run(["dpkg-deb", "--root-owner-group", "-Zgzip", "-b", stage, deb],
                   check=True, stdout=subprocess.DEVNULL)
    tar_stream = subprocess.check_output(["dpkg-deb", "--fsys-tarfile", deb])
    frame = folder / "data.tar.zst"
    with frame.open("wb") as out:
        subprocess.run(["zstd", "-q", "-c", "--long=23", "-"], check=True, input=tar_stream, stdout=out)
    description = subprocess.run(["zstd", "-lv", frame], check=True, capture_output=True, text=True)
    if "8388608 B" not in description.stdout + description.stderr:
        raise RuntimeError("streaming fixture must declare an 8 MiB Zstd window")
    subprocess.run(["ar", "d", deb, "data.tar.gz"], check=True)
    subprocess.run(["ar", "q", deb, frame], check=True)
    return deb


def extract_hello_deb(qcow2: Path, out_deb: Path, tmp: Path):
    raw = tmp / "pure.raw"
    p2 = tmp / "p2.ext2"
    subprocess.run(["qemu-img", "convert", "-f", "qcow2", "-O", "raw", str(qcow2), str(raw)], check=True)
    with raw.open("rb") as f:
        f.seek(1024 + 128 + 32)
        first_lba, last_lba = struct.unpack("<QQ", f.read(16))
    subprocess.run(
        ["dd", f"if={raw}", f"of={p2}", "bs=512", f"skip={first_lba}",
         f"count={last_lba - first_lba + 1}", "conv=sparse", "status=none"],
        check=True,
    )
    raw.unlink(missing_ok=True)
    subprocess.run(
        ["debugfs", "-R", f"dump var/cache/apt/archives/hello-resolute_2.10-1_amd64.deb {out_deb}", str(p2)],
        check=True, capture_output=True,
    )
    p2.unlink(missing_ok=True)


def make_pure_repo(folder: Path, sample: Path) -> Path:
    arch = subprocess.check_output(["dpkg-deb", "-f", sample, "Architecture"], text=True).strip()
    if arch not in {"amd64", "arm64"}:
        raise ValueError(f"unsupported fixture architecture: {arch}")
    web = folder / "served"
    distro = web / "repo/dists/check"
    index = distro / f"main/binary-{arch}"
    index.mkdir(parents=True)
    pool = web / "repo/pool"
    pool.mkdir()
    archives = [sample, add_streaming_deb(folder, sample, arch)]
    for codec in ("xz", "zstd"):
        stage = folder / codec
        subprocess.run(["dpkg-deb", "-R", str(sample), str(stage)], check=True)
        control = stage / "DEBIAN/control"
        control.write_text(
            control.read_text().replace("Package: hello-resolute", f"Package: hello-{codec}")
            + "Depends: missing-package | hello-resolute (= 2.10-1)\n"
        )
        (stage / "usr/bin/hello").rename(stage / f"usr/bin/hello-{codec}")
        deb = folder / f"hello-{codec}_2.10-1_{arch}.deb"
        subprocess.run(["dpkg-deb", "--root-owner-group", f"-Z{codec}", "-b", str(stage), str(deb)],
                       check=True, stdout=subprocess.DEVNULL)
        archives.append(deb)

    records = []
    for deb in archives:
        data = deb.read_bytes()
        (pool / deb.name).write_bytes(data)
        metadata = subprocess.check_output(["dpkg-deb", "-f", str(deb)]).rstrip(b"\n")
        records.append(metadata + f"\nFilename: pool/{deb.name}\nSize: {len(data)}\nSHA256: {sha256(data).hexdigest()}\n\n".encode())
    content = b"".join(records)
    (index / "Packages").write_bytes(content)
    (index / "Packages.gz").write_bytes(compress(content, mtime=0))

    release = (
        "Origin: Resolute Pure-Rust QA\nLabel: Resolute Signed Test\nSuite: check\nCodename: check\n"
        f"Date: {formatdate(usegmt=True)}\nArchitectures: {arch}\nComponents: main\n"
    )
    for name, fn in (("SHA256", sha256), ("SHA512", sha512)):
        release += name + ":\n"
        for prog in ("Packages", "Packages.gz"):
            item = index / prog
            release += f" {fn(item.read_bytes()).hexdigest()} {item.stat().st_size} {item.relative_to(distro)}\n"
    (distro / "Release").write_text(release)
    pubkey, signed = sign_fixture(folder / "signing", release.encode())
    (web / "test-key.asc").write_text(pubkey)
    (distro / "InRelease").write_bytes(signed)

    bad = web / "bad/dists/check"
    bad.mkdir(parents=True)
    tampered = signed.replace(b"Label: Resolute Signed Test", b"Label: Altered Signature Data")
    assert tampered != signed
    (bad / "InRelease").write_bytes(tampered)

    altered = web / "bad-index/dists/check"
    (altered / f"main/binary-{arch}").mkdir(parents=True)
    (altered / "InRelease").write_bytes(signed)
    for name in ("Packages", "Packages.gz"):
        orig = (index / name).read_bytes()
        (altered / f"main/binary-{arch}" / name).write_bytes(bytes([orig[0] ^ 1]) + orig[1:])
    return web


def run_cmd(p, cmd: str, want_rc: int = 0, marker: str | None = None) -> str:
    p.sendline(cmd)
    p.expect(r"resolute(?:-recovery)?# ")
    out = p.before.replace("\r", "")
    p.sendline("echo __rc__$?")
    p.expect(r"(?m)^__rc__(\d+)\r*\n")
    rc = int(p.match.group(1))
    p.expect(r"resolute(?:-recovery)?# ")
    if rc != want_rc or (marker and marker not in out):
        raise RuntimeError(f"cmd={cmd!r} rc={rc} (want {want_rc}) marker={marker!r}\n{out}")
    return out


def qemu_cmd(overlay: Path, dist: Path) -> list[str]:
    return [
        "qemu-system-x86_64", "-machine", "q35", "-accel", "tcg", "-cpu", "max", "-smp", "1", "-m", "32",
        "-nodefaults", "-no-reboot", "-display", "none", "-device", "VGA", "-monitor", "none", "-serial", "stdio",
        "-kernel", str(dist / "resolute-kernel"),
        "-append", "earlycon loglevel=3 console=ttyS0 root=/dev/vda2 rootfstype=ext2 rw init=/usr/local/sbin/vm-init",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=4",
        "-drive", f"if=none,id=root,format=qcow2,file={overlay}",
        "-device", "virtio-blk-pci,drive=root,disable-legacy=on,queue-size=64,num-queues=1,discard=off,write-zeroes=off,event_idx=off,indirect_desc=off,queue_reset=off",
        "-device", "virtio-rng-pci,disable-legacy=on",
        "-device", "virtio-serial-pci,disable-legacy=on", "-chardev", "null,id=quiet", "-device", "virtconsole,chardev=quiet",
        "-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0,disable-legacy=on",
    ]


def main():
    with tempfile.TemporaryDirectory() as tmp:
        t = Path(tmp)
        deb = t / "hello-resolute_2.10-1_amd64.deb"
        extract_hello_deb(DIST / "resolute-pure-rust.qcow2", deb, t)
        web = make_pure_repo(t, deb)
        httpd = ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHTTP, directory=str(web)))
        port = httpd.server_address[1]
        threading.Thread(target=httpd.serve_forever, daemon=True).start()
        try:
            ovl = t / "ovl.qcow2"
            subprocess.run(
                ["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2",
                 "-b", str(DIST / "resolute-pure-rust.qcow2"), str(ovl)],
                check=True,
            )
            cmd = qemu_cmd(ovl, DIST)
            logs = []
            p = pexpect.spawn(cmd[0], cmd[1:], encoding="utf-8", codec_errors="replace", timeout=60, echo=False)
            p.expect(r"resolute(?:-recovery)?# ")
            steps = [
                ("rm -f /var/cache/apt/archives/hello-resolute*.deb", 0, None),
                (f"/usr/lib/apt/apt-helper download-file http://10.0.2.2:{port}/test-key.asc /etc/apt/trusted.gpg.d/test.asc", 0, None),
                (f"fetch http://10.0.2.2:{port}/test-key.asc /tmp/fetch.asc", 0, None),
                ("cmp /etc/apt/trusted.gpg.d/test.asc /tmp/fetch.asc", 0, None),
                (f"echo 'deb [signed-by=/etc/apt/trusted.gpg.d/test.asc] http://10.0.2.2:{port}/bad check main' > /etc/apt/sources.list", 0, None),
                ("apt-get update", 100, "BADSIG"),
                (f"echo 'deb [signed-by=/etc/apt/trusted.gpg.d/test.asc] http://10.0.2.2:{port}/bad-index check main' > /etc/apt/sources.list", 0, None),
                ("apt-get update", 100, "Hash Sum mismatch"),
                (f"echo 'deb [signed-by=/etc/apt/trusted.gpg.d/test.asc] http://10.0.2.2:{port}/repo check main' > /etc/apt/sources.list", 0, None),
                ("apt-get update", 0, "Reading package lists... Done"),
                ("apt-get install -y hello-xz hello-zstd", 0, "Setting up hello-zstd"),
                ("apt-get install -y hello-stream", 0, "Setting up hello-stream"),
                ("sha256sum /usr/share/hello-stream/data", 0, STREAM_SHA256),
                ("hello && hello-xz && hello-zstd", 0, "Hello, world!"),
                ("apt-cache policy hello-resolute", 0, "Installed: 2.10-1"),
                ("echo 'alpha beta' | sed 's/beta/gamma/' | grep gamma", 0, "alpha gamma"),
                ("sha256sum /usr/bin/hello", 0, "/usr/bin/hello"),
            ]
            for c, wrc, mrk in steps:
                out = run_cmd(p, c, wrc, mrk)
                logs.append(f"$ {c} (rc={wrc})\n{out}\n")
            p.sendline("exit")
            p.expect_exact("Syncing virtual disk. Powering off.")
            p.expect(pexpect.EOF)
            p.close()

            # Reboot overlay to verify persistence
            p2 = pexpect.spawn(cmd[0], cmd[1:], encoding="utf-8", codec_errors="replace", timeout=60, echo=False)
            p2.expect(r"resolute(?:-recovery)?# ")
            out_r = run_cmd(p2, "hello && hello-xz && hello-zstd", 0, "Hello, world!")
            logs.append(f"$ [reboot] hello\n{out_r}\n")
            out_r = run_cmd(p2, "sha256sum /usr/share/hello-stream/data", 0, STREAM_SHA256)
            logs.append(f"$ [reboot] sha256sum /usr/share/hello-stream/data\n{out_r}\n")
            p2.sendline("exit")
            p2.expect_exact("Syncing virtual disk. Powering off.")
            p2.expect(pexpect.EOF)
            p2.close()

            # Offline e2fsck -fn
            raw = t / "check.raw"
            p2_ext = t / "check.ext2"
            subprocess.run(["qemu-img", "convert", "-f", "qcow2", "-O", "raw", str(ovl), str(raw)], check=True)
            with raw.open("rb") as f:
                f.seek(1024 + 128 + 32)
                first_lba, last_lba = struct.unpack("<QQ", f.read(16))
            subprocess.run(
                ["dd", f"if={raw}", f"of={p2_ext}", "bs=512", f"skip={first_lba}",
                 f"count={last_lba - first_lba + 1}", "conv=sparse", "status=none"],
                check=True,
            )
            fsck = subprocess.run(["e2fsck", "-fn", str(p2_ext)], capture_output=True, text=True, check=True)
            logs.append(f"$ e2fsck -fn\n{fsck.stdout}\n")
            LOG.write_text("\n".join(logs))
            print("PASS: Pure-Rust x86_64 32 MiB NAT signed apt-get (GOODSIG, BADSIG, Hash Sum mismatch, install, sysbox, reboot, e2fsck clean)")
        finally:
            httpd.shutdown()


if __name__ == "__main__":
    main()
