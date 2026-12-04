#!/usr/bin/env python3
"""Boot an AArch64 Rust kernel and test the official Ubuntu dynamic loader."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

import pexpect

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--kernel", type=Path, required=True)
parser.add_argument("--disk", type=Path, required=True)
parser.add_argument("--evidence", type=Path, required=True)
parser.add_argument("--ram", type=int, default=64)
args = parser.parse_args()
args.evidence.mkdir(parents=True, exist_ok=True)
prompt = "resolute-rescue# "

with tempfile.TemporaryDirectory(prefix="resolute-abi-") as work:
    disk = Path(work) / "rootfs.ext2"
    shutil.copyfile(args.disk, disk)
    for boot in (1, 2):
        log_file = args.evidence / f"boot-{boot}.log"
        early = args.evidence / f"kernel-{boot}.log"
        cmdline = "earlycon loglevel=3 console=hvc0 root=/dev/vda rootfstype=ext2 rw init=/usr/local/sbin/resolute-rescue"
        command = [
            os.environ.get("QEMU_SYSTEM_AARCH64", "qemu-system-aarch64"),
            "-machine", "virt-10.0,gic-version=3", "-accel", "tcg", "-cpu", "cortex-a72",
            "-smp", "1", "-m", f"{args.ram}M", "-nodefaults", "-no-user-config",
            "-display", "none", "-monitor", "none", "-no-reboot", "-nic", "none",
            "-serial", f"file:{early}", "-device", "virtio-serial-device",
            "-chardev", "stdio,id=guest,signal=off", "-device", "virtconsole,chardev=guest",
            "-kernel", str(args.kernel), "-append", cmdline,
            "-global", "virtio-mmio.force-legacy=false",
            "-drive", f"if=none,id=root,format=raw,file={disk}", "-device", "virtio-blk-device,drive=root",
        ]
        boot_start = time.monotonic()
        with log_file.open("w") as log, pexpect.spawn(
            command[0], command[1:], encoding="utf-8", codec_errors="replace", timeout=22, echo=False
        ) as vm:
            vm.logfile_read = log
            vm.expect_exact(prompt)
            print(f"Boot {boot} at {args.ram} MiB in {time.monotonic() - boot_start:.2f}s", flush=True)
            vm.sendline("/usr/bin/resolute-abi; echo __exit__$?")
            vm.expect_exact("ARM64-ABI-PASS glibc interpreter, TPIDR_EL0, TLS errno and close syscall")
            vm.expect_exact("__exit__0")
            vm.expect_exact(prompt)
            if boot == 1:
                vm.sendline("echo arm64-persist > /root/abi-check && sync")
            else:
                vm.sendline("cat /root/abi-check")
                vm.expect(r"(?m)^arm64-persist\r*$")
            vm.expect_exact(prompt)
            vm.sendline("sync && poweroff")
            vm.expect(pexpect.EOF)
            vm.close()
            if vm.exitstatus != 0:
                raise RuntimeError(f"QEMU exited with status {vm.exitstatus}")
    with (args.evidence / "e2fsck.log").open("w") as log:
        subprocess.run(["e2fsck", "-fn", disk], stdout=log, stderr=subprocess.STDOUT, check=True)
print("PASS AArch64 official glibc, Rust kernel, TPIDR_EL0, syscall, two clean boots, ext2 persistence")
