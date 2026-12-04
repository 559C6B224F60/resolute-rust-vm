#!/usr/bin/env python3
"""Exercise maintainer-script failures, recovery, upgrade and removal in QEMU."""
import argparse
from functools import partial
from http.server import ThreadingHTTPServer
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading

import pexpect

from verify_pure_rust_vm import e2fsck_qcow2_p2

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROJECT / "13-ARM64内核与EL0用户态"))
sys.path.insert(0, str(PROJECT / "14-Rust核心系统重写"))
from verify_arm64 import board_cmd
from verify_pure_rust_apt import QuietHTTP, qemu_cmd, run_cmd

NAME = "resolute-lifecycle"
PAYLOAD = f"/usr/share/{NAME}/payload"
JOURNAL = "/root/lifecycle-journal"


def make_deb(root, version):
    stage = root / f"package-{version}"
    control = stage / "DEBIAN"
    control.mkdir(parents=True)
    control.chmod(0o755)
    (control / "control").write_text(
        f"Package: {NAME}\nVersion: {version}\nArchitecture: all\n"
        "Maintainer: Resolute VM QA <qa@example.invalid>\n"
        "Description: Unit package for the zero-libc guest transaction test\n"
    )
    payload = stage / PAYLOAD.lstrip("/")
    payload.parent.mkdir(parents=True)
    payload.write_text(f"payload-{version}\n")
    if version == 1:
        (payload.parent / "obsolete").write_text("superseded at upgrade\n")
    journal = (
        f"""printf '%s:%s:%s:%s\\n' "$DPKG_MAINTSCRIPT_NAME" "$1" "$2" "$3" >> {JOURNAL}\n"""
    )
    scripts = {
        "preinst": (f"test ! -e {PAYLOAD}\n" if version == 1 else f"test -e {PAYLOAD}\n")
        + ("dpkg --configure -a && exit 99\n" if version == 1 else "")
        + journal,
        "postinst": "set -e\n" + f"test -e {PAYLOAD}\n" + journal
        + "test -e /root/allow-configure\n"
        + "printf 'configured\\n' > /root/lifecycle-configured\n",
        "prerm": f"test -e {PAYLOAD}\n" + journal,
        "postrm": f"test ! -e {PAYLOAD}\n" + journal,
    }
    if version == 0:
        scripts = {"preinst": "exit 7\n"}
    for name, body in scripts.items():
        script = control / name
        script.write_text("#!/bin/sh -e\n" + body)
        script.chmod(0o755)
    deb = root / f"lifecycle-{version}.deb"
    subprocess.run(["dpkg-deb", "--root-owner-group", "-Zgzip", "-b", stage, deb],
                   check=True, stdout=subprocess.DEVNULL)
    return deb


def make_trigger_deb(root, listens):
    package = "resolute-trigger-listener" if listens else "resolute-trigger-sender"
    stage = root / package
    control = stage / "DEBIAN"
    control.mkdir(parents=True)
    control.chmod(0o755)
    (control / "control").write_text(
        f"Package: {package}\nVersion: 1\nArchitecture: all\n"
        "Maintainer: Resolute VM QA <qa@example.invalid>\n"
        "Description: Named trigger fixture\n"
    )
    action = "interest-noawait" if listens else "activate-noawait"
    (control / "triggers").write_text(f"{action} resolute-refresh\n")
    if listens:
        postinst = control / "postinst"
        postinst.write_text(
            '#!/bin/sh -e\nif test "$1" = triggered; then\n'
            "    test -e /root/allow-trigger\n"
            '''    printf '%s:%s\\n' "$1" "$2" >> /root/trigger-journal\n'''
            "fi\n"
        )
        postinst.chmod(0o755)
    deb = root / f"{package}.deb"
    subprocess.run(["dpkg-deb", "--root-owner-group", "-Zgzip", "-b", stage, deb],
                   check=True, stdout=subprocess.DEVNULL)
    return deb


def extra_steps(architecture, listener, sender, base):
    sample = f"/var/cache/apt/archives/hello-resolute_2.10-1_{architecture}.deb"
    return [
        ("dpkg-divert --local --add --no-rename /usr/bin/hello", 0, "Adding diversion"),
        ("printf 'local copy\\n' > /usr/bin/hello", 0, None),
        (f"dpkg -i {sample}", 0, "Setting up hello-resolute"),
        ("cat /usr/bin/hello", 0, "local copy"),
        ("/usr/bin/hello.distrib", 0, "Hello, world!"),
        ("dpkg-query -L hello-resolute", 0, "/usr/bin/hello"),
        ("dpkg -P hello-resolute", 0, "Purging hello-resolute"),
        ("test ! -e /usr/bin/hello.distrib && cat /usr/bin/hello", 0, "local copy"),
        ("dpkg-divert --local --remove --no-rename /usr/bin/hello && rm /usr/bin/hello", 0, None),
        ("dpkg-divert --package hello-resolute --add --no-rename /usr/bin/hello", 0, "Adding diversion"),
        (f"dpkg -i {sample} && hello", 0, "Hello, world!"),
        ("test ! -e /usr/bin/hello.distrib && dpkg -P hello-resolute", 0, "Purging hello-resolute"),
        ("dpkg-divert --package hello-resolute --remove --no-rename /usr/bin/hello", 0, None),
        ("printf 'original\\n' > /tmp/rename && printf 'saved\\n' > /tmp/rename.distrib", 0, None),
        ("dpkg-divert --local --add --rename /tmp/rename", 2, "rename would overwrite"),
        ("cat /tmp/rename /tmp/rename.distrib", 0, "original\nsaved"),
        ("rm /tmp/rename.distrib && dpkg-divert --local --add --rename /tmp/rename", 0, "Adding diversion"),
        ("test ! -e /tmp/rename && cat /tmp/rename.distrib", 0, "original"),
        ("dpkg-divert --local --remove --rename /tmp/rename", 0, None),
        ("test ! -e /tmp/rename.distrib && cat /tmp/rename", 0, "original"),
        ("dpkg-trigger --check-supported", 0, None),
        (f"/usr/lib/apt/apt-helper download-file {base}/{listener.name} /tmp/listener.deb", 0, None),
        (f"/usr/lib/apt/apt-helper download-file {base}/{sender.name} /tmp/sender.deb", 0, None),
        ("dpkg -i /tmp/listener.deb", 0, "Setting up resolute-trigger-listener"),
        ("dpkg -i /tmp/sender.deb", 2, "maintainer script failed: resolute-trigger-listener.postinst"),
        ("dpkg-query -s resolute-trigger-sender", 0, "Status: install ok installed"),
        ("test ! -e /root/trigger-journal", 0, None),
    ]


def run_session(command, evidence, actions, exit_code):
    outputs = []
    with evidence.open("w") as log, pexpect.spawn(
        command[0], command[1:], echo=False, encoding="utf-8", timeout=45,
    ) as vm:
        vm.logfile_read = log
        vm.expect(r"resolute(?:-recovery)?# ")
        for stmt, expected_code, marker in actions:
            print(f"$ {stmt}", flush=True)
            output = run_cmd(vm, stmt, expected_code, marker)
            outputs.append(output)
            print(output, flush=True)
        vm.sendline("exit")
        vm.expect(pexpect.EOF)
        vm.close()
        if vm.exitstatus != exit_code:
            raise RuntimeError(f"unclean shutdown: {vm.exitstatus}")
    return outputs


def verify(dist, architecture, ram, evidence):
    evidence.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="resolute-lifecycle-") as work:
        root = Path(work)
        files = [make_deb(root, version) for version in range(3)]
        listener = make_trigger_deb(root, True)
        sender = make_trigger_deb(root, False)
        http = partial(QuietHTTP, directory=root)
        with ThreadingHTTPServer(("127.0.0.1", 0), http) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            base = f"http://10.0.2.2:{server.server_port}"
            if architecture == "arm64":
                disk = root / "disk.ext2"
                shutil.copyfile(dist / "rootfs.ext2", disk)
                command = board_cmd("qemu-system-aarch64", dist / "resolute-arm64-v02.rom", disk, ram, network=True)
                exit_code = 0
            else:
                disk = root / "disk.qcow2"
                subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2",
                                "-b", (dist / "resolute-pure-rust.qcow2").resolve(), disk], check=True)
                command = qemu_cmd(disk, dist)
                command[command.index("-m") + 1] = str(ram)
                exit_code = 33
            downloads = [(f"/usr/lib/apt/apt-helper download-file {base}/{deb.name} /tmp/{deb.name}",
                          0, None) for deb in files]
            install = [
                ("dpkg -i /tmp/lifecycle-0.deb", 2, "maintainer script failed"),
                (f"test ! -e {PAYLOAD}", 0, None),
                (f"dpkg-query -s {NAME}", 1, "no packages found"),
                ("dpkg -i /tmp/lifecycle-1.deb", 2, "another package transaction holds the database lock"),
                (f"dpkg-query -s {NAME}", 0, "Status: install ok half-configured"),
                ("dpkg --audit", 0, f"Package {NAME} is not fully configured."),
                ("test ! -e /root/lifecycle-configured", 0, None),
                (f"cat {PAYLOAD}", 0, "payload-1"),
            ]
            run_session(command, evidence / "first-boot.log", downloads + install, exit_code)
            upgrade_and_remove = [
                (f"dpkg-query -s {NAME}", 0, "Status: install ok half-configured"),
                (": > /root/allow-configure && dpkg --configure -a", 0, f"Setting up {NAME}"),
                ("cat /root/lifecycle-configured", 0, "configured"),
                (f"dpkg-query -s {NAME}", 0, "Status: install ok installed"),
                ("dpkg --unpack /tmp/lifecycle-2.deb", 0, f"Unpacking {NAME} (2)"),
                (f"dpkg-query -s {NAME}", 0, "Status: install ok unpacked"),
                (f"test ! -e /usr/share/{NAME}/obsolete", 0, None),
                (f"dpkg --configure {NAME}", 0, f"Setting up {NAME} (2)"),
                (f"cat {PAYLOAD}", 0, "payload-2"),
                (f"dpkg -r {NAME}", 0, f"Removing {NAME}"),
                (f"test ! -e {PAYLOAD}", 0, None),
                (f"dpkg-query -s {NAME}", 0, "Status: deinstall ok config-files"),
                (f"dpkg -P {NAME}", 0, f"Purging {NAME}"),
                (f"dpkg-query -s {NAME}", 1, "no packages found"),
                ("dpkg --audit", 0, None),
            ]
            run_session(command, evidence / "second-boot.log", upgrade_and_remove, exit_code)
            expected = [
                "preinst:install::", "postinst:configure::", "postinst:configure::",
                "prerm:upgrade:2:", "preinst:upgrade:1:2", "postinst:configure:1:",
                "prerm:remove::", "postrm:remove::", "postrm:purge::",
            ]
            read_journal = f"cat {JOURNAL}"
            third = [(read_journal, 0, None), *extra_steps(architecture, listener, sender, base)]
            journal, *_ = run_session(command, evidence / "third-boot.log", third, exit_code)
            actual = [line for line in journal.splitlines() if line and line != read_journal]
            if actual != expected:
                raise RuntimeError(f"unexpected maintainer script order and arguments: {actual!r}")
            trigger_recovery = [
                (": > /root/allow-trigger && dpkg --triggers-only --pending", 0, None),
                ("dpkg-trigger --no-await resolute-refresh && dpkg-trigger --no-await resolute-refresh", 0, None),
                ("dpkg --triggers-only -a && dpkg --triggers-only -a", 0, None),
                ("cat /root/trigger-journal", 0, None),
            ]
            trigger_log = run_session(command, evidence / "fourth-boot.log", trigger_recovery, exit_code)[-1]
            trigger_output = [line for line in trigger_log.splitlines()
                              if line and line != "cat /root/trigger-journal"]
            if trigger_output != ["triggered:resolute-refresh"] * 2:
                raise RuntimeError(f"unexpected trigger activations: {trigger_output!r}")
            server.shutdown()
        if architecture == "arm64":
            with (evidence / "e2fsck.log").open("w") as log:
                subprocess.run(["e2fsck", "-fn", disk], check=True, stdout=log, stderr=subprocess.STDOUT)
        else:
            e2fsck_qcow2_p2(disk, root, evidence / "e2fsck.log")
    print(f"PASS {architecture} {ram} MiB: maintainer scripts, database lock, failure recovery, "
          "upgrade, remove and purge, diversions, named triggers, reboot and e2fsck", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", required=True, type=Path)
    parser.add_argument("--arch", required=True, choices=("amd64", "arm64"))
    parser.add_argument("--ram", required=True, type=int)
    parser.add_argument("--evidence", required=True, type=Path)
    args = parser.parse_args()
    verify(args.dist, args.arch, args.ram, args.evidence)
