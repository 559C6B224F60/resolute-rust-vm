#!/usr/bin/env python3
"""Boot both ARM64 images and verify the production console, share, TLS and storage."""

import argparse
from contextlib import contextmanager
from functools import partial
from hashlib import sha256
from http.server import ThreadingHTTPServer
import os
from pathlib import Path
import re
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile
import threading

import pexpect

HANDOFF = Path(__file__).resolve().parents[1]
ROOT = HANDOFF.parent
sys.path.insert(0, str(HANDOFF / "14-Rust核心系统重写"))
from verify_pure_rust_apt import QuietHTTP, make_pure_repo, run_cmd

PROMPT = "resolute# "
PROXIES = ("http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY", "all_proxy", "ALL_PROXY")
PURE = "pure"
UBUNTU = "ubuntu"
DISKS = {PURE: "rootfs.ext2", UBUNTU: "resolute-ubuntu-arm64.qcow2"}
KERNELS = {PURE: "resolute-arm64-v02.rom", UBUNTU: "resolute-arm64-kernel"}


def launcher(variant):
    return ROOT / "scripts" / ("start-arm64-ubuntu.sh" if variant == UBUNTU else "start-arm64-pure-rust.sh")


def environment(dist, ram, cpu, network=False, **options):
    env = {k: v for k, v in os.environ.items() if k not in PROXIES
           and not k.startswith(("VM_", "RESOLUTE_"))}
    env.update(RESOLUTE_DIST=str(dist), VM_RAM=str(ram), VM_CPU=cpu,
               VM_ACCEL="tcg", VM_NET="nat" if network else "off")
    env.update({k: str(v) for k, v in options.items()})
    return env


def snapshot(source, destination, variant):
    destination.mkdir()
    shutil.copyfile(source / KERNELS[variant], destination / KERNELS[variant])
    disk = destination / DISKS[variant]
    if variant == UBUNTU:
        subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2",
                        "-b", str(source / DISKS[variant]), disk], check=True)
    else:
        shutil.copyfile(source / DISKS[variant], disk)
    return disk


@contextmanager
def console(variant, env, log):
    with log.open("w", encoding="utf-8") as out, pexpect.spawn(
        "sh", [str(launcher(variant))], env=env, encoding="utf-8",
        codec_errors="replace", echo=False, timeout=900,
    ) as guest:
        guest.logfile_read = out
        guest.expect_exact(PROMPT, timeout=45)
        yield guest
        guest.sendline("exit")
        guest.expect(pexpect.EOF, timeout=45)
        guest.close()
        assert guest.exitstatus == 0, guest.exitstatus


def execute(variant, env, command, expected=0):
    result = subprocess.run(["sh", str(launcher(variant)), "--run", command],
                            env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            text=True, timeout=180)
    print(f"$ {variant}: {command}\n{result.stdout}", end="", flush=True)
    assert result.returncode == expected, (result.returncode, expected, result.stdout)
    return result.stdout


def clock_and_run(dist, variant, ram, cpu):
    env = environment(dist, ram, cpu, VM_SNAPSHOT=1)
    assert any(
        re.fullmatch(r"\d{4}", row) and int(row) >= 2026
        for row in execute(variant, env, "date +%Y").splitlines()
    )
    execute(variant, env, "exit 42", expected=42)
    print(f"PASS {variant} {cpu} {ram} MiB offline RTC and --run exit 0/42", flush=True)


def share_roundtrip(dist, variant, ram, cpu, temp):
    folder = temp / "share"
    folder.mkdir()
    (folder / "host").mkdir()
    content = bytes(range(256)) * 301
    (folder / "host" / "a b.bin").write_bytes(content)
    (folder / "host" / "a b.bin").chmod(0o640)
    env = environment(dist, ram, cpu, network=True, VM_SHARE=folder, VM_SNAPSHOT=1)
    command = "vm-share ls && vm-share pull host /tmp/shared && vm-share push /tmp/shared guest"
    output = execute(variant, env, command)
    assert "host/a b.bin" in output, output
    guest = folder / "guest" / "a b.bin"
    assert sha256(guest.read_bytes()).digest() == sha256(content).digest()
    assert guest.stat().st_mode & 0o777 == 0o640
    (folder / "guest-only.txt").write_text("first\n")
    execute(variant, env, "mkdir -p /workspace; echo second >/workspace/second; vm-share sync /workspace")
    assert (folder / "second").read_text().strip() == "second"
    print(f"PASS {variant} share tree SHA-256, permissions and bidirectional sync", flush=True)


def terminal(dist, evidence):
    env = environment(dist, 8, "cortex-a53")
    with console(PURE, env, evidence / "pty-pure.log") as guest:
        guest.send("echo editx\x1b[D-\x7f\x1b[C\x7f\r")
        guest.expect(r"(?m)^edit\r*\n")
        guest.expect_exact(PROMPT)
        guest.send("\x1b[A\r")
        guest.expect(r"(?m)^edit\r*\n")
        guest.expect_exact(PROMPT)
        guest.send("echo abort\x03")
        guest.expect_exact("^C")
        guest.expect_exact(PROMPT)
        guest.send("echo word\x17kept\r")
        guest.expect(r"(?m)^kept\r*\n")
        guest.expect_exact(PROMPT)
        run_cmd(guest, "echo completion > /root/resolute-ux-complete", 0, None)
        guest.send("cat /root/resolute-ux-com\t\r")
        guest.expect(r"(?m)^completion\r*\n")
        guest.expect_exact(PROMPT)
        guest.sendline("vi /root/ux-vi.txt")
        guest.expect_exact("\x1b[?1049h")
        guest.send("ifull screen\r\x1b:wq\r")
        guest.expect_exact("\x1b[?1049l")
        guest.expect_exact(PROMPT)
        run_cmd(guest, "cat /root/ux-vi.txt", 0, "full screen")
        run_cmd(guest, "grep -q 'echo edit' /root/.history", 0, None)
        run_cmd(guest, "printf 'echo pipe-preserved\\n' | sh", 0, "pipe-preserved")
    with console(PURE, env, evidence / "pty-pure-reboot.log") as guest:
        run_cmd(guest, "grep -q 'echo edit' /root/.history && cat /root/ux-vi.txt", 0, "full screen")
    print("PASS 8 MiB UART PTY cursor, history, Ctrl+C/W, completion, vi and pipe input", flush=True)


@contextmanager
def server(directory, context=None):
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHTTP, directory=directory)) as httpd:
        if context is not None:
            httpd.socket = context.wrap_socket(httpd.socket, server_side=True)
        thread = threading.Thread(target=httpd.serve_forever, daemon=True)
        thread.start()
        try:
            yield httpd.server_port
        finally:
            httpd.shutdown()
            thread.join()


def certificate(temp):
    key, ca, leaf, req, private, ext = [temp / path for path in (
        "ca.key", "ca.pem", "leaf.pem", "leaf.csr", "leaf.key", "leaf.cnf",
    )]
    ext.write_text("basicConstraints=CA:FALSE\nsubjectAltName=IP:10.0.2.2\n")
    for arguments in [
        ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key,
         "-out", ca, "-days", "3", "-subj", "/CN=Resolute ARM64 QA CA",
         "-addext", "basicConstraints=critical,CA:TRUE"],
        ["req", "-new", "-newkey", "rsa:2048", "-nodes", "-keyout", private,
         "-out", req, "-subj", "/CN=10.0.2.2"],
        ["x509", "-req", "-in", req, "-CA", ca, "-CAkey", key,
         "-CAcreateserial", "-out", leaf, "-days", "3", "-extfile", ext],
    ]:
        subprocess.run(["openssl", *arguments], check=True, capture_output=True)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.minimum_version = context.maximum_version = ssl.TLSVersion.TLSv1_3
    context.load_cert_chain(leaf, private)
    return ca, context


def pure_tls(dist, scratch, evidence):
    package = scratch / "hello-resolute_2.10-1_arm64.deb"
    disk = dist / DISKS[PURE]
    subprocess.run(["debugfs", "-R", f"dump /var/cache/apt/archives/{package.name} {package}",
                    disk], check=True, capture_output=True)
    web = make_pure_repo(scratch, package)
    ca, context = certificate(scratch)
    # Only the public trust anchor goes into the test server's document root.
    shutil.copyfile(ca, web / "qa-ca.pem")
    env = environment(dist, 8, "cortex-a53", network=True)
    with server(web) as http, server(web, context) as tls, console(
        PURE, env, evidence / "pure-8MiB-tls.log",
    ) as guest:
        uri = f"https://10.0.2.2:{tls}"
        export_source = lambda signed_repo: (
            f"printf '%s\\n' 'deb [signed-by=/etc/apt/qa.asc] {uri}/{signed_repo} check main' > /etc/apt/sources.list"
        )
        for command, code, marker in [
            (f"fetch {uri}/test-key.asc /tmp/rejected", 100, "UnknownIssuer"),
            ("mkdir -p /etc/ssl/certs", 0, None),
            (f"fetch http://10.0.2.2:{http}/qa-ca.pem /etc/ssl/certs/ca-certificates.crt", 0, None),
            (f"fetch {uri}/test-key.asc /etc/apt/qa.asc SHA256:{sha256((web / 'test-key.asc').read_bytes()).hexdigest()}", 0, None),
            (export_source("bad"), 0, None),
            ("apt update", 100, "BADSIG"),
            (export_source("repo"), 0, None),
            ("apt update", 0, "GOODSIG"),
            (f"rm -f /var/cache/apt/archives/{package.name}", 0, None),
            ("apt install -y hello-xz", 0, "Setting up hello-xz"),
            ("hello-xz", 0, "Hello, world!"),
        ]:
            print(f"$ {command}", flush=True)
            print(run_cmd(guest, command, code, marker), flush=True)
    with console(PURE, env, evidence / "pure-8MiB-tls-reboot.log") as guest:
        run_cmd(guest, "hello-xz", 0, "Hello, world!")
    subprocess.run(["e2fsck", "-fn", disk], check=True)
    print("PASS pure ARM64 8 MiB TLS 1.3, untrusted certificate and wrong signature rejection", flush=True)


def storage(dist, scratch, evidence):
    disk = scratch / "data.ext2"
    with disk.open("wb") as data:
        data.truncate(24 * 1024 * 1024)
    env = environment(dist, 64, "max", VM_DATA_DISK=disk)
    with console(UBUNTU, {**env, "VM_INIT_DATA_DISK": "1"}, evidence / "ubuntu-data.log") as guest:
        for command, marker in [
            ("grep ' /data ' /proc/mounts", "/dev/vdb"),
            ("echo data-persist > /data/marker", None),
            ("mkdir -p /etc/resolute/services.d", None),
            ("printf 'echo service-ready\\nexec /usr/bin/sleep 3600\\n' > /etc/resolute/services.d/ux", None),
            ("vm-service enable ux && vm-service start ux", None),
            ("vm-service status ux", "running"),
            ("vm-service logs ux", "service-ready"),
            ("vm-service stop ux", None),
        ]:
            run_cmd(guest, command, 0, marker)
        run_cmd(guest, "vm-service status ux", 1, "stopped")
    with console(UBUNTU, env, evidence / "ubuntu-data-reboot.log") as guest:
        run_cmd(guest, "cat /data/marker", 0, "data-persist")
        run_cmd(guest, "vm-service status ux", 0, "running")
        for package in ("libc6", "libpam0g", "perl-base"):
            run_cmd(guest, f"apt list --installed | grep '^{package}:'", 0, package)
    subprocess.run(["e2fsck", "-fn", disk], check=True)
    print("PASS Ubuntu /data provision/reattach, vm-service lifecycle and retained ABI packages", flush=True)


def ubuntu_console(dist, evidence):
    with socket.socket() as reserve:
        reserve.bind(("127.0.0.1", 0))
        host_port = reserve.getsockname()[1]
    guest_port = 18080
    env = environment(dist, 64, "max", network=True, VM_PORT=f"{host_port}:{guest_port}")
    with console(UBUNTU, env, evidence / "ubuntu-console.log") as guest:
        run_cmd(guest, "echo ubuntu-history-record", 0, "ubuntu-history-record")
        perl = ('$|=1; my $s=IO::Socket::INET->new(LocalAddr=>"10.0.2.15",LocalPort=>' + str(guest_port) +
                ',Listen=>1,ReuseAddr=>1) or die $!; print "listener-ready\\n"; '
                'my $c=$s->accept or die $!; print $c "port-forward-ok\\n";')
        guest.sendline(f"/usr/bin/perl -MIO::Socket::INET -e '{perl}'")
        guest.expect(r"(?m)^listener-ready\r*\n", timeout=30)
        with socket.create_connection(("127.0.0.1", host_port), timeout=10) as client:
            assert client.makefile("rb").readline() == b"port-forward-ok\n"
        guest.expect_exact(PROMPT)
        run_cmd(guest, "tty-resize 32 100 && stty size", 0, "32 100")
        run_cmd(guest, "vm-doctor", 0, "MemTotal:")
        run_cmd(guest, "vm-top", 0, "PID")
    with console(UBUNTU, environment(dist, 64, "max"), evidence / "ubuntu-console-reboot.log") as guest:
        run_cmd(guest, "grep -q '^echo ubuntu-history-record$' /root/.sh_history", 0, None)
    print("PASS Ubuntu port forwarding, tty-resize, diagnostics and persistent yash history", flush=True)


def stress(dist, scratch, evidence, ram):
    env = environment(dist, ram, "max", network=True)
    mirror = ROOT / "tests" / "suites" / "ubuntu-arm64-mirror"
    with server(mirror) as port, console(UBUNTU, env, evidence / f"ubuntu-stress-{ram}.log") as guest:
        uri = f"http://10.0.2.2:{port}"
        run_cmd(guest, "printf 'Types: deb\\nURIs: " + uri + "\\nSuites: resolute\\n"
                       "Components: main universe\\nSigned-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\\n'"
                       " > /etc/apt/sources.list.d/ubuntu.sources", 0, None)
        run_cmd(guest, "apt update", 0, "Reading package lists... Done")
        command = " ".join(
            f"dd if=/dev/zero of=/root/stress-{n} bs=65536 count=512 & p{n}=$!;"
            for n in range(4)
        )
        command += ' apt install -y jq tree hello; rc=$?; '
        command += ' '.join(f'wait "$p{n}" || rc=1;' for n in range(4))
        command += ' sync; exit "$rc"'
        run_cmd(guest, f"/bin/sh -c '{command}'", 0, "Setting up hello")
    with console(UBUNTU, env, evidence / f"ubuntu-stress-{ram}-reboot.log") as guest:
        run_cmd(guest, "jq --version && tree --version && hello", 0, "Hello, world!")
        digest = sha256(bytes(32 * 1024 * 1024)).hexdigest()
        output = run_cmd(guest, "sha256sum /root/stress-0 /root/stress-1 /root/stress-2 /root/stress-3",
                         0, digest)
        assert output.count(digest) == 4, output
    image = dist / DISKS[UBUNTU]
    raw = scratch / "stress.ext2"
    subprocess.run(["qemu-img", "check", "-q", image], check=True)
    subprocess.run(["qemu-img", "convert", "-O", "raw", image, raw], check=True)
    with (evidence / f"ubuntu-stress-{ram}-e2fsck.log").open("w") as log:
        subprocess.run(["e2fsck", "-fn", raw], check=True, stdout=log, stderr=subprocess.STDOUT)
    print(f"PASS Ubuntu {ram} MiB 4x32 MiB dd, signed installation, reboot and e2fsck", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pure", type=Path, default=HANDOFF / "resolute-pure-rust-arm64")
    parser.add_argument("--ubuntu", type=Path, default=HANDOFF / "resolute-ubuntu-arm64")
    parser.add_argument("--evidence", type=Path, default=ROOT / "tests" / "evidence" / "v3.0-arm64")
    parser.add_argument("--check", nargs="+", choices=("clock", "share", "terminal", "tls", "storage", "console", "512", "1024"))
    args = parser.parse_args()
    checks = args.check or ("clock", "share", "terminal", "tls", "storage", "console", "512", "1024")
    args.evidence.mkdir(parents=True, exist_ok=True)
    for check in checks:
        with tempfile.TemporaryDirectory(prefix=f"resolute-{check}-") as temp:
            scratch = Path(temp)
            if check in ("clock", "share"):
                for variant, source, memory, cpu in (
                    (PURE, args.pure, 8, "cortex-a53"), (UBUNTU, args.ubuntu, 64, "max"),
                ):
                    if check == "clock":
                        clock_and_run(source.resolve(), variant, memory, cpu)
                    else:
                        sharing = scratch / variant
                        sharing.mkdir()
                        share_roundtrip(source.resolve(), variant, memory, cpu, sharing)
                if check == "clock":
                    clock_and_run(args.pure.resolve(), PURE, 16, "cortex-a53")
                    clock_and_run(args.ubuntu.resolve(), UBUNTU, 64, "cortex-a72")
            elif check in ("terminal", "tls"):
                dist = scratch / PURE
                snapshot(args.pure.resolve(), dist, PURE)
                if check == "terminal":
                    terminal(dist, args.evidence)
                else:
                    pure_tls(dist, scratch, args.evidence)
            else:
                dist = scratch / UBUNTU
                snapshot(args.ubuntu.resolve(), dist, UBUNTU)
                if check == "storage":
                    storage(dist, scratch, args.evidence)
                elif check == "console":
                    ubuntu_console(dist, args.evidence)
                else:
                    stress(dist, scratch, args.evidence, int(check))


if __name__ == "__main__":
    main()
