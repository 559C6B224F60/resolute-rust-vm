#!/usr/bin/env python3
"""Exercise the zero-libc TLS 1.3 helper and signed APT over HTTPS at 32 MiB."""
from functools import partial
from hashlib import sha256
from http.server import ThreadingHTTPServer
from pathlib import Path
import os
import socketserver
import ssl
import struct
import subprocess
import tempfile
import tarfile
import threading

import pexpect

from verify_pure_rust_apt import DIST, QuietHTTP, STREAM_SHA256, extract_hello_deb, make_pure_repo, qemu_cmd, run_cmd


class Dns(socketserver.BaseRequestHandler):
    def handle(self):
        data, sock = self.request
        question = b"\x06mirror\x08resolute\x04test\x00\x00\x01\x00\x01"
        if len(data) >= 12 and data[12:] == question:
            response = data[:2] + struct.pack(">HHHHH", 0x8180, 1, 1, 0, 0) + question
            response += b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 5, 4) + bytes([10, 0, 2, 2])
            sock.sendto(response, self.client_address)
            print("Received guest DNS query for mirror.resolute.test", flush=True)


def make_tls(work):
    ca, key, leaf, leaf_key, request, config = (work / name for name in (
        "ca.pem", "ca.key", "server.pem", "server.key", "server.csr", "server.cnf",
    ))
    config.write_text("basicConstraints=CA:FALSE\nsubjectAltName=DNS:mirror.resolute.test\n")
    for command in [
        ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2",
         "-keyout", key, "-out", ca, "-subj", "/CN=Resolute QA CA",
         "-addext", "basicConstraints=critical,CA:TRUE"],
        ["req", "-new", "-newkey", "rsa:2048", "-nodes", "-keyout", leaf_key, "-out", request,
         "-subj", "/CN=mirror.resolute.test"],
        ["x509", "-req", "-in", request, "-out", leaf, "-CA", ca, "-CAkey", key,
         "-CAcreateserial", "-days", "2", "-extfile", config],
    ]:
        subprocess.run(["openssl", *command], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.minimum_version = ssl.TLSVersion.TLSv1_3
    context.maximum_version = ssl.TLSVersion.TLSv1_3
    context.load_cert_chain(leaf, leaf_key)
    for private in (key, leaf_key):
        private.unlink()
    return ca, context


def shutdown(vm):
    vm.sendline("exit")
    vm.expect_exact("Syncing virtual disk. Powering off.")
    vm.expect(pexpect.EOF)
    vm.close()
    if vm.exitstatus != 33:
        raise RuntimeError(f"unclean QEMU exit: {vm.exitstatus}")


def run():
    evidence = Path(os.environ.get("RESOLUTE_QA_TLS_EVIDENCE", "pure-rust-tls-evidence"))
    evidence.mkdir(parents=True, exist_ok=True)
    official = Path(os.environ["RESOLUTE_QA_UBUNTU_MIRROR"])
    pristine = DIST / "resolute-pure-rust.qcow2"
    with tempfile.TemporaryDirectory(prefix="resolute-pure-tls-") as temp:
        work = Path(temp)
        sample = work / "hello-resolute_2.10-1_amd64.deb"
        extract_hello_deb(pristine, sample, work)
        web = make_pure_repo(work, sample)
        (web / "ubuntu").symlink_to(official.resolve())
        base = Path(os.environ["RESOLUTE_QA_UBUNTU_BASE"])
        with tarfile.open(base, "r:gz") as archive:
            member = next(item for item in archive if item.name.removeprefix("./")
                          == "usr/share/keyrings/ubuntu-archive-keyring.gpg")
            stream = archive.extractfile(member)
            assert stream is not None
            (web / "ubuntu-archive-keyring.gpg").write_bytes(stream.read())
        ubuntu_key_hash = sha256((web / "ubuntu-archive-keyring.gpg").read_bytes()).hexdigest()

        ca, context = make_tls(work)
        key_hash = sha256((web / "test-key.asc").read_bytes()).hexdigest()
        (web / "ca.pem").write_bytes(ca.read_bytes())
        with ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHTTP, directory=web)) as http, \
             ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHTTP, directory=web)) as https, \
             socketserver.UDPServer(("127.0.0.1", 53), Dns) as dns:
            https.socket = context.wrap_socket(https.socket, server_side=True)
            servers = [http, https, dns]
            threads = [threading.Thread(target=server.serve_forever, daemon=True) for server in servers]
            for thread in threads:
                thread.start()
            try:
                disk = work / "tls.qcow2"
                subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2",
                                "-b", pristine.resolve(), disk], check=True)
                command = qemu_cmd(disk, DIST)
                tls = f"https://mirror.resolute.test:{https.server_port}"
                wrong = f"https://10.0.2.2:{https.server_port}"
                tcp = f"http://10.0.2.2:{http.server_port}"
                path = "/repo/dists/check/InRelease"
                apt = "/usr/lib/apt/apt-helper download-file"
                tests = [
                    ("printf 'nameserver 10.0.2.2\\n' > /etc/resolv.conf", 0, None),
                    (f"{apt} {tls}{path} /tmp/archive", 100, "UnknownIssuer"),
                    ("mkdir -p /etc/ssl/certs", 0, None),
                    (f"{apt} {tcp}/ca.pem /etc/ssl/certs/ca-certificates.crt", 0, None),
                    (f"{apt} {wrong}{path} /tmp/archive", 100, "NotValidForNameContext"),
                    (f"{apt} {tls}{path} /tmp/archive", 0, None),
                    (f"{apt} {tls}/ubuntu/dists/resolute/InRelease /tmp/ubuntu-InRelease", 0, None),
                    (f"sha256sum /tmp/ubuntu-InRelease", 0, sha256((official / "dists/resolute/InRelease").read_bytes()).hexdigest()),
                    (f"{apt} {tls}/ubuntu-archive-keyring.gpg /etc/apt/ubuntu-archive-keyring.gpg SHA256:{ubuntu_key_hash}", 0, None),
                    ("gpgv --keyring /etc/apt/ubuntu-archive-keyring.gpg /tmp/ubuntu-InRelease", 0, "Good signature"),
                    (f"{apt} {tls}/test-key.asc /etc/apt/test.asc SHA256:{key_hash}", 0, None),
                    (f"printf 'deb [signed-by=/etc/apt/test.asc] {tls}/repo check main\\n' > /etc/apt/sources.list", 0, None),
                    ("apt-get update", 0, "GOODSIG"),
                    ("apt-get install -y hello-xz hello-zstd hello-stream", 0, "Setting up hello-stream"),
                    ("sha256sum /usr/share/hello-stream/data", 0, STREAM_SHA256),
                    ("hello && hello-xz && hello-zstd", 0, "Hello, world!"),
                ]
                for stage, checks in (("install", tests), ("reboot", [
                    ("hello && hello-xz && hello-zstd", 0, "Hello, world!"),
                    ("sha256sum /usr/share/hello-stream/data", 0, STREAM_SHA256),
                ])):
                    with (evidence / f"{stage}.log").open("w") as log, pexpect.spawn(
                        command[0], command[1:], encoding="utf-8", timeout=65, echo=False,
                    ) as vm:
                        vm.logfile_read = log
                        vm.expect(r"resolute(?:-recovery)?# ")
                        for cmd, rc, marker in checks:
                            print(f"$ {cmd}", flush=True)
                            print(run_cmd(vm, cmd, rc, marker), flush=True)
                        shutdown(vm)
                fs = work / "root.ext2"
                raw = work / "disk.raw"
                subprocess.run(["qemu-img", "convert", "-O", "raw", disk, raw], check=True)
                with raw.open("rb") as stream:
                    stream.seek(1024 + 128 + 32)
                    start, end = struct.unpack("<QQ", stream.read(16))
                subprocess.run([
                    "dd", f"if={raw}", f"of={fs}", "bs=4M", "iflag=skip_bytes,count_bytes",
                    f"skip={start * 512}", f"count={(end - start + 1) * 512}", "conv=sparse", "status=none",
                ], check=True)
                subprocess.run(["e2fsck", "-fn", fs], check=True)
                print("PASS zero-libc TLS 1.3 at 32 MiB: DNS, CA and hostname validation, official archive signature, signed APT, reboot persistence and e2fsck")
            finally:
                for server in servers:
                    server.shutdown()
                for thread in threads:
                    thread.join()


if __name__ == "__main__":
    run()
