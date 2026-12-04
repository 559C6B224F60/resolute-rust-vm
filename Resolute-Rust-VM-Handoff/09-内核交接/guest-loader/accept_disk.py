"""Cold-boot a private v0.7 disk copy twice, checking user space and persistence."""
import argparse
import base64
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import pexpect

from boot_disk import board
from verify_loader import KERNEL_SHA256, require

PROMPT = "resolute# "


def hash_file(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def run_session(rom, kernel, disk, memory, report, commands, timeout):
    command = board(rom, disk, kernel, memory, snapshot=False)
    with report.open("w", encoding="utf-8") as log:
        with pexpect.spawn(command[0], command[1:], encoding="utf-8", codec_errors="replace",
                           timeout=timeout, echo=False) as vm:
            vm.logfile_read = log
            try:
                vm.expect_exact(PROMPT)
                for statement, text in commands:
                    vm.sendline(statement)
                    vm.expect_exact(PROMPT)
                    output = vm.before.replace("\r", "")
                    vm.sendline(r'printf "__rc__%s\n" "$?"')
                    vm.expect(r"(?m)^__rc__(\d+)\r*$")
                    status = vm.match[1]
                    require(status == "0", f"{statement!r} exited {status}")
                    if text is not None:
                        require(text in output.splitlines(), f"unexpected {statement!r} response: {output!r}")
                    vm.expect_exact(PROMPT)
                vm.sendline("exit")
                vm.expect_exact("Syncing virtual disk. Powering off.")
                vm.expect(pexpect.EOF)
                vm.close()
                require(vm.exitstatus == 33, f"unexpected QEMU shutdown status {vm.exitstatus}")
            except (pexpect.EOF, pexpect.TIMEOUT) as error:
                raise RuntimeError(f"{report.name}: {type(error).__name__} with serial tail {vm.before[-2000:]!r}") from error


def package_checks(deb):
    expected = "b6e9bef3c865aa17757cd9ffa820c05a37833f8a6b58287afc9f32dedb345965"
    require(hash_file(deb) == expected, "wrong frozen Ubuntu Hello package")
    encoded = base64.b64encode(deb.read_bytes()).decode("ascii")
    transfer = [
        ("printf '%s' '" + encoded[i:i + 1024] + "' >>/tmp/resolute-hello.b64", None)
        for i in range(0, len(encoded), 1024)
    ]
    return [("rm -f /tmp/resolute-hello.b64", None)] + transfer + [
        ("base64 -d /tmp/resolute-hello.b64 >/tmp/resolute-hello.deb", None),
        ("printf '%s  %s\\n' " + expected + " /tmp/resolute-hello.deb | sha256sum -c", "/tmp/resolute-hello.deb: OK"),
        ("dpkg -i /tmp/resolute-hello.deb", None),
        ("dpkg-query -W hello", "hello\t2.10-5build1"),
        ("hello", "Hello, world!"),
        ("dpkg --purge hello", None),
        ("! command -v hello", None),
    ]


def accept(args):
    require(hash_file(args.kernel) == KERNEL_SHA256, "wrong frozen kernel")
    original = hash_file(args.disk)
    args.logs.mkdir(parents=True, exist_ok=True)
    (args.logs / "result.log").unlink(missing_ok=True)
    qemu = board(args.rom, args.disk, args.kernel, args.memory, snapshot=True)[0]
    version = subprocess.check_output([qemu, "--version"], text=True).splitlines()[0]
    (args.logs / "configuration.log").write_text(
        f"{version}\nROM SHA-256 {hash_file(args.rom)}\nKernel SHA-256 {KERNEL_SHA256}\n"
        f"Original disk SHA-256 {original}\nTCG q35 1 vCPU, {args.memory} MiB\n"
    )
    with tempfile.TemporaryDirectory(prefix="resolute-root-boot-") as name:
        disk = Path(name) / "acceptance.qcow2"
        shutil.copyfile(args.disk, disk)
        run_session(args.rom, args.kernel, disk, args.memory, args.logs / "first-serial.log", [
            ("test -d /proc/1", None),
            ("vm-status", None),
            ('count=$(printf tiny | wc -c) && test "$count" = 4 && printf "pipeline bytes %s\\n" "$count"', "pipeline bytes 4"),
            (r"printf 'persisted-from-rust-rom\n' >/root/resolute-firmware-note && sync", None),
        ], args.timeout)
        run_session(args.rom, args.kernel, disk, args.memory, args.logs / "reboot-serial.log", [
            ("cat /root/resolute-firmware-note", "persisted-from-rust-rom"),
        ], args.timeout)
        require(hash_file(disk) != original, "private disk did not change")
        if args.hello_deb is not None:
            run_session(args.rom, args.kernel, disk, args.memory, args.logs / "ubuntu-package.log",
                        package_checks(args.hello_deb), args.timeout)
    require(hash_file(args.disk) == original, "source disk changed")
    message = f"PASS q35 {args.memory} MiB: two cold boots, userspace, pipeline, disk persistence, clean shutdown"
    if args.hello_deb is not None:
        message += "\nPASS frozen Ubuntu amd64 Hello package: checksum, install, execute, query and purge"
    (args.logs / "result.log").write_text(message + "\n")
    print(message)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rom", required=True, type=Path)
    parser.add_argument("--kernel", required=True, type=Path)
    parser.add_argument("--disk", required=True, type=Path)
    parser.add_argument("--logs", required=True, type=Path)
    parser.add_argument("--memory", type=int, choices=(32, 40, 48, 64, 96), default=48)
    parser.add_argument("--timeout", type=int, default=20)
    parser.add_argument("--hello-deb", type=Path, help="also test the frozen Ubuntu Hello package offline")
    args = parser.parse_args()
    try:
        accept(args)
    except (RuntimeError, ValueError) as error:
        sys.exit(str(error))
