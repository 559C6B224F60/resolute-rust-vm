#!/usr/bin/env python3
"""Exercise the compatibility launchers under concurrent disk and APT work."""
import argparse
from functools import partial
from hashlib import sha256
from http.server import ThreadingHTTPServer
import os
from pathlib import Path
from shlex import quote
import subprocess
import sys
import tempfile
import threading
import time

import pexpect

from verify_pure_rust_apt import QuietHTTP, run_cmd

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROJECT / "12-Rust包管理与用户态"))
from verify_pure_rust_vm import e2fsck_qcow2_p2

RAM = {"dev": 256, "heavy": 512}
CPUS = {"dev": 2, "heavy": 4}
BYTES = 32 * 1024 * 1024
BLOCK = 64 * 1024


def exercise(launcher, environment, actions, log):
    outputs = []
    with log.open("w") as serial, pexpect.spawn(
        "sh", [str(launcher)], env=environment, echo=False, encoding="utf-8", timeout=150,
    ) as guest:
        guest.logfile_read = serial
        guest.expect(r"resolute(?:-recovery)?# ")
        for command, marker in actions:
            start = time.monotonic()
            output = run_cmd(guest, command, 0, marker)
            outputs.append(output)
            print(f"$ {command}\n{output.rstrip()}\n  [{time.monotonic() - start:.2f}s]", flush=True)
        guest.sendline("exit")
        guest.expect(pexpect.EOF)
        guest.close()
        if guest.exitstatus != 0:
            raise RuntimeError(f"launcher did not report a clean shutdown: {guest.exitstatus}")
    return outputs


def file_check(path, digest):
    return (f"sha256sum {path}", f"{digest}  {path}")


def verify(args, profile):
    arm = args.arch == "arm64"
    cpus = CPUS[profile]
    filename = "resolute-ubuntu-arm64.qcow2" if arm else "resolute-rust.qcow2"
    kernel = "resolute-arm64-kernel" if arm else "resolute-kernel"
    evidence = args.evidence / profile
    evidence.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    for var in ("VM_RAM", "VM_SMP", "VM_FWD", "VM_SNAPSHOT", "VM_DATA_DISK"):
        env.pop(var, None)
    env.update(VM_PROFILE=profile, VM_ACCEL="tcg", VM_BOOT="direct", VM_NET="nat")
    if arm:
        env["VM_SMP"] = str(cpus)
    digest = sha256(bytes(BYTES)).hexdigest()
    host = partial(QuietHTTP, directory=args.mirror)
    with tempfile.TemporaryDirectory(prefix="resolute-profiles-") as scratch, \
            ThreadingHTTPServer(("127.0.0.1", 0), host) as server:
        scratch = Path(scratch)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        disk = scratch / filename
        subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2",
                        "-b", str((args.dist / filename).resolve()), str(disk)], check=True)
        (scratch / kernel).symlink_to((args.dist / kernel).resolve())
        env["RESOLUTE_DIST"] = str(scratch)
        link = f"http://10.0.2.2:{server.server_port}"
        source = (
            f"Types: deb\\nURIs: {link}\\nSuites: resolute\\nComponents: main universe\\n"
            "Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\\n"
        )
        paths = [f"/root/stress-{index}" for index in range(cpus)]
        jobs = []
        for index, path in enumerate(paths):
            jobs.append(f"resolute-sysbox dd if=/dev/zero of={path} bs={BLOCK} count={BYTES // BLOCK} & p{index}=$!")
        pkg = "jq tree hello" if arm else "jq tree"
        jobs.append(f"apt-get -y install {pkg}")
        jobs.extend(f'wait "$p{index}"' for index in range(cpus))
        jobs.append("sync")
        commands = [
            ("resolute-sysbox nproc", str(cpus)),
            ("cat /proc/meminfo", "MemAvailable:"),
            (f"printf '{source}' > /tmp/stress.sources", None),
            ("apt-get -o Dir::Etc::sourcelist=/tmp/stress.sources -o Dir::Etc::sourceparts=- update", "GOODSIG"),
            ("/bin/bash -ec " + quote("; ".join(jobs)), "Setting up jq"),
            ("printf '42\\n' | jq -M . && tree --version", "42"),
            *[file_check(path, digest) for path in paths],
            ("cat /proc/meminfo", "MemAvailable:"),
        ]
        outputs = exercise(args.launcher, env, commands, evidence / "serial.log")
        cpu_lines = [line for line in outputs[0].splitlines()
                     if line and line != "resolute-sysbox nproc"]
        if cpu_lines != [str(cpus)]:
            raise RuntimeError(f"guest enumerated unexpected CPU count: {cpu_lines!r}")
        second = [
            ("printf '42\\n' | jq -M . && tree --version", "42"),
            *[file_check(path, digest) for path in paths],
            ("rm " + " ".join(paths) + " && sync && cat /proc/meminfo", "MemAvailable:"),
        ]
        exercise(args.launcher, env, second, evidence / "reboot.log")
        server.shutdown()
        if arm:
            raw = scratch / "root.ext2"
            subprocess.run(["qemu-img", "convert", "-O", "raw", disk, raw], check=True)
            with (evidence / "e2fsck.log").open("w") as log:
                subprocess.run(["e2fsck", "-fn", raw], check=True, stdout=log, stderr=subprocess.STDOUT)
        else:
            e2fsck_qcow2_p2(disk, scratch, evidence / "e2fsck.log")
    print(f"PASS {args.arch} {RAM[profile]} MiB / {cpus} vCPU: {cpus} concurrent 32 MiB files, "
          "official signed batch install, reboot hashes and e2fsck", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, required=True)
    parser.add_argument("--arch", choices=("x86_64", "arm64"), required=True)
    parser.add_argument("--mirror", type=Path, required=True)
    parser.add_argument("--launcher", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--profile", choices=tuple(RAM), action="append")
    options = parser.parse_args()
    for selected in options.profile or RAM:
        verify(options, selected)
