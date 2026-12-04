#!/usr/bin/env python3
"""Test signed HTTP installation over QEMU VirtIO-net at 8 and 16 MiB."""
import argparse
from contextlib import ExitStack
from functools import partial
from hashlib import sha256
from http.server import ThreadingHTTPServer
import os
from pathlib import Path
import shutil
import socketserver
import struct
import subprocess
import sys
import tempfile
import threading
import time

import pexpect

from verify_arm64 import PROMPT, board_cmd, sha256_file

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "14-Rust核心系统重写"))
from verify_pure_rust_apt import QuietHTTP, STREAM_SHA256, make_pure_repo, run_cmd


class DnsFixture(socketserver.BaseRequestHandler):
    def handle(self):
        query, sock = self.request
        question = b"\x06mirror\x08resolute\x04test\x00\x00\x01\x00\x01"
        if query[12:] == question:
            reply = query[:2] + struct.pack(">HHHHH", 0x8180, 1, 1, 0, 0) + question
            reply += b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 5, 4) + bytes([10, 0, 2, 2])
            sock.sendto(reply, self.client_address)
            self.server.answers += 1


def boot(qemu, rom, disk, memory, evidence, steps, timeout):
    command = board_cmd(qemu, rom, disk, memory, network=True)
    start = time.monotonic()
    with evidence.open("w") as log, pexpect.spawn(
        command[0], command[1:], encoding="utf-8", codec_errors="replace",
        timeout=timeout, echo=False,
    ) as vm:
        vm.logfile_read = log
        vm.expect_exact("VirtIO-net IPv4 ready")
        vm.expect_exact(PROMPT)
        elapsed = time.monotonic() - start
        for command, rc, marker in steps:
            print(f"{memory} MiB $ {command}", flush=True)
            run_cmd(vm, command, rc, marker)
        vm.sendline("exit")
        vm.expect_exact("Syncing & powering off.")
        vm.expect(pexpect.EOF)
        vm.close()
        if vm.exitstatus != 0:
            raise RuntimeError(f"Guest did not power off cleanly at {memory} MiB")
    return elapsed


def verify(qemu, rom, original, evidence, timeout, wide_window, memories, dns_test=False):
    evidence.mkdir(parents=True, exist_ok=True)
    disk_hash = sha256_file(original)
    with tempfile.TemporaryDirectory(prefix="resolute-arm64-net-") as work, ExitStack() as stack:
        work = Path(work)
        sample = work / "hello-resolute_2.10-1_arm64.deb"
        subprocess.run([
            "debugfs", "-R", f"dump /var/cache/apt/archives/{sample.name} {sample}", original,
        ], check=True, capture_output=True)
        web = make_pure_repo(work, sample)
        key = sha256((web / "test-key.asc").read_bytes()).hexdigest()
        server = ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHTTP, directory=str(web)))
        if dns_test:
            dns = stack.enter_context(socketserver.UDPServer(("127.0.0.1", 53), DnsFixture))
            dns.answers = 0
            resolver = threading.Thread(target=dns.serve_forever, daemon=True)
            resolver.start()
            stack.callback(resolver.join)
            stack.callback(dns.shutdown)
        host = f"http://{'mirror.resolute.test' if dns_test else '10.0.2.2'}:{server.server_port}"
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            source_line = f"deb [signed-by=/etc/apt/test.asc] {host}"
            initial = [
                (f"rm -f /var/cache/apt/archives/{sample.name}", 0, None),
                (f"/usr/lib/apt/apt-helper download-file {host}/test-key.asc /etc/apt/test.asc SHA256:{key}", 0, None),
                (f"fetch {host}/test-key.asc /tmp/fetched.asc SHA256:{key}", 0, None),
                ("cmp /etc/apt/test.asc /tmp/fetched.asc", 0, None),
                (f"printf '%s\\n' '{source_line}/bad check main' > /etc/apt/sources.list", 0, None),
                ("apt-get update", 100, "BADSIG"),
                (f"printf '%s\\n' '{source_line}/bad-index check main' > /etc/apt/sources.list", 0, None),
                ("apt-get update", 100, "Hash Sum mismatch"),
                (f"printf '%s\\n' '{source_line}/repo check main' > /etc/apt/sources.list", 0, None),
                ("apt-get update", 0, "GOODSIG"),
                (f"/usr/lib/apt/apt-helper download-file {host}/repo/dists/check/InRelease /tmp/InRelease", 0, None),
                ("gpgv --keyring /etc/apt/test.asc --status-fd 1 /tmp/InRelease", 0, "GOODSIG"),
                ("apt-get install -y hello-xz hello-zstd", 0, "Setting up hello-zstd"),
                ("hello && hello-xz && hello-zstd", 0, "Hello, world!"),
            ]
            if dns_test:
                initial.insert(0, ("printf 'nameserver 10.0.2.2\\n' > /etc/resolv.conf", 0, None))
            reload = [
                ("hello && hello-xz && hello-zstd", 0, "Hello, world!"),
                ("apt-get remove -y hello-xz hello-zstd", 0, "Removing hello-zstd"),
                ("dpkg-query -s hello-zstd", 0, "Status: deinstall ok config-files"),
                ("test -e /usr/bin/hello-xz", 1, None),
                ("test -e /usr/bin/hello-zstd", 1, None),
            ]
            if wide_window:
                checksum = ("sha256sum /usr/share/hello-stream/data", 0, STREAM_SHA256)
                initial.extend([("apt-get install -y hello-stream", 0, "Setting up hello-stream"), checksum])
                reload.append(checksum)
            for memory in memories:
                disk = work / f"verify-{memory}.ext2"
                shutil.copyfile(original, disk)
                answers = dns.answers if dns_test else 0
                t1 = boot(qemu, rom, disk, memory, evidence / f"net-{memory}-boot1.log", initial, timeout)
                if dns_test and dns.answers == answers:
                    raise RuntimeError(f"no DNS traffic at {memory} MiB")
                t2 = boot(qemu, rom, disk, memory, evidence / f"net-{memory}-boot2.log", reload, timeout)
                with (evidence / f"net-{memory}-e2fsck.log").open("w") as log:
                    subprocess.run(["e2fsck", "-fn", disk], check=True, stdout=log, stderr=subprocess.STDOUT)
                print(
                    f"PASS ARM64 {memory} MiB: boot {t1:.2f}s/{t2:.2f}s, signed HTTP, "
                    "BAD signature and index rejection, gzip/XZ/Zstd, persistence and e2fsck"
                    + (", guest IPv4 DNS" if dns_test else "")
                    + (", 8 MiB Zstd window stream" if wide_window else ""),
                    flush=True,
                )
        finally:
            server.shutdown()
            server.server_close()
            thread.join()
    if sha256_file(original) != disk_hash:
        raise RuntimeError("Source image was changed during verification")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rom", required=True, type=Path)
    parser.add_argument("--disk", required=True, type=Path)
    parser.add_argument("--evidence", required=True, type=Path)
    parser.add_argument("--timeout", default=45, type=int)
    parser.add_argument("--wide-window", action="store_true", help="Also install a 920 kB file in an 8 MiB Zstd window")
    parser.add_argument("--dns", action="store_true", help="Use a DNS fixture at 127.0.0.1:53")
    parser.add_argument("--ram", type=int, choices=(8, 16), action="append")
    args = parser.parse_args()
    verify(
        os.getenv("QEMU_SYSTEM_AARCH64", "qemu-system-aarch64"), args.rom, args.disk,
        args.evidence, args.timeout, args.wide_window, args.ram or (8, 16),
        args.dns,
    )
