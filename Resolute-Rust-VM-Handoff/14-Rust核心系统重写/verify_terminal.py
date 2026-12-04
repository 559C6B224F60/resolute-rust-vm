#!/usr/bin/env python3
"""Test the shared Rust terminal applets inside both QEMU guest architectures."""
import argparse
import os
from pathlib import Path
from shlex import quote
import shutil
import subprocess
import sys
import tempfile

import pexpect

from verify_pure_rust_apt import qemu_cmd, run_cmd

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROJECT / "13-ARM64内核与EL0用户态"))
from verify_arm64 import board_cmd


def verify(dist, variant, evidence):
    with tempfile.TemporaryDirectory(prefix="resolute-terminal-") as work:
        work = Path(work)
        env = os.environ.copy()
        if variant == "arm64-micro":
            disk = work / "rootfs.ext2"
            shutil.copyfile(dist / "rootfs.ext2", disk)
            command = board_cmd("qemu-system-aarch64", dist / "resolute-arm64-v02.rom", disk, 8)
        else:
            filename = {
                "x86-micro": "resolute-pure-rust.qcow2",
                "x86-ubuntu": "resolute-rust.qcow2",
                "arm64-ubuntu": "resolute-ubuntu-arm64.qcow2",
            }[variant]
            disk = work / filename
            subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2",
                            "-b", (dist / filename).resolve(), disk], check=True)
            if variant == "arm64-ubuntu":
                (work / "resolute-arm64-kernel").symlink_to((dist / "resolute-arm64-kernel").resolve())
                env["RESOLUTE_DIST"] = str(work)
                env["VM_ACCEL"] = "tcg"
                launcher = Path(os.environ.get("RESOLUTE_ARM64_LAUNCHER",
                                               PROJECT.parent / "start-macos-arm64-ubuntu.sh"))
                command = ["sh", str(launcher)]
            else:
                command = qemu_cmd(disk, dist)

        prefix = "resolute-sysbox " if variant.endswith("ubuntu") else ""
        tests = [
            (f"printf 'b\\na\\nb\\n' | {prefix}sort -u", ["a", "b"]),
            (f"printf '2\\n10\\n1\\n' | {prefix}sort -nr", ["10", "2", "1"]),
            (f"printf 'a\\na\\nb\\n' | {prefix}uniq -c", ["2 a", "1 b"]),
            (f"printf 'a,b,c\\n' | {prefix}cut -d, -f2-", ["b,c"]),
            (f"printf 'alpha\\n' | {prefix}tr a-z A-Z", ["ALPHA"]),
            (f"printf 'one' | {prefix}tee /tmp/io && printf 'two' | {prefix}tee -a /tmp/io", []),
            ("cat /tmp/io; echo", ["onetwo"]),
            (f"{prefix}dd if=/tmp/io of=/tmp/copied bs=3 count=1 && cat /tmp/copied; echo", ["one"]),
            (f"{prefix}stat -c %s /tmp/copied", ["3"]),
            (f"{prefix}df /", ["Filesystem"]),
            (f"{prefix}du -s /tmp", ["/tmp"]),
            (f"{prefix}basename /tmp/file.txt .txt", ["file"]),
            (f"{prefix}dirname /tmp/file.txt", ["/tmp"]),
            ("ln -s /tmp/copied /tmp/test-link", []),
            (f"{prefix}readlink /tmp/test-link", ["/tmp/copied"]),
            (f"{prefix}realpath /tmp/../tmp/test-link", ["/tmp/copied"]),
            (f"{prefix}seq 1 2 5", ["1", "3", "5"]),
            (f"{prefix}yes confirmed | head -n 1", ["confirmed"]),
            (f"{prefix}expr 8 + 2", ["10"]),
            (f"printf 'a,b,c\\nd,e,f\\n' | {prefix}awk -F, '{{print NR, $2, $NF}}'", ["1 b c", "2 e f"]),
            (f"printf 'note\\nitem3\\n' | {prefix}awk '/^item/ {{print $0}}'", ["item3"]),
            (f"printf 'a\\nentry=old\\n.\\n1s/old/new/\\nwq\\n' | {prefix}ed -s /tmp/edited && cat /tmp/edited",
             ["entry=new"]),
            (": > /tmp/empty && test -e /tmp/empty", []),
        ]
        evidence.parent.mkdir(parents=True, exist_ok=True)
        with evidence.open("w") as log, pexpect.spawn(
            command[0], command[1:], env=env, encoding="utf-8", timeout=30, echo=False,
        ) as vm:
            vm.logfile_read = log
            vm.expect(r"resolute(?:-recovery)?# ")
            for stmt, expected in tests:
                print(f"$ {stmt}", flush=True)
                out = run_cmd(vm, stmt)
                lines = [line for line in out.splitlines() if line and line != stmt]
                if stmt.startswith(f"{prefix}df "):
                    assert lines and lines[0].startswith(expected[0]) and len(lines) >= 2, out
                elif stmt.startswith(f"{prefix}du "):
                    assert lines and lines[0].endswith("\t" + expected[0]), out
                elif expected and lines != expected:
                    raise RuntimeError(f"unexpected terminal output for {stmt}: {out!r}")
            if variant.endswith("micro"):
                scripts = [
                    ('render() { printf "%s:%s\\n" "$1" "$2"; return 7; }; render first second',
                     "", 7, "first:second"),
                    ('case "$1" in setup|ready) echo selected ;; *) echo missed ;; esac',
                     " example ready", 0, "selected"),
                    ('''trap 'printf "exit=%s\\n" "$?"' EXIT; exit 6''',
                     "", 6, "exit=6"),
                    ("""printf '%s\\n' '$HOME'""", "", 0, "$HOME"),
                    ("f() { echo pipeline; }; f | wc -l", "", 0, "1"),
                ]
                for script, operands, rc, expected in scripts:
                    stmt = "/bin/sh -c " + quote(script) + operands
                    print(f"$ {stmt}", flush=True)
                    output = run_cmd(vm, stmt, rc, expected)
                    lines = [line for line in output.splitlines() if line and line != stmt]
                    if lines != [expected]:
                        raise RuntimeError(f"unexpected shell output for {stmt}: {output!r}")
            vm.sendline("exit")
            vm.expect(pexpect.EOF)
            vm.close()
            exit_code = 33 if variant.startswith("x86") else 0
            if vm.exitstatus != exit_code:
                raise RuntimeError(f"unclean shutdown: {vm.exitstatus}")
        if variant == "arm64-micro":
            subprocess.run(["e2fsck", "-fn", disk], check=True)
        else:
            subprocess.run(["qemu-img", "check", "-q", disk], check=True)
        print(f"PASS {variant}: 18 Rust terminal applets, shell execution, and clean shutdown", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, required=True)
    parser.add_argument("--variant", required=True,
                        choices=("arm64-micro", "arm64-ubuntu", "x86-micro", "x86-ubuntu"))
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    verify(args.dist, args.variant, args.evidence)
