#!/usr/bin/env python3
"""Verify ARM64 EL1->EL0 kernel + writable ext2 + #![no_std] EL0 userspace at 8 MiB and 16 MiB."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

import pexpect

PROMPT = "resolute# "


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def board_cmd(qemu: str, rom: Path, disk: Path, memory: int, cpu: str = "cortex-a53", *, network: bool = False) -> list[str]:
    esc = lambda p: str(p.resolve()).replace(",", ",,")
    command = [
        qemu,
        "-machine", "virt-10.0,secure=off,virtualization=off,gic-version=2",
        "-accel", "tcg",
        "-cpu", cpu,
        "-m", f"{memory}M",
        "-smp", "1",
        "-nodefaults", "-no-user-config", "-display", "none",
        "-no-reboot", "-monitor", "none", "-serial", "stdio",
        "-bios", str(rom),
        "-global", "virtio-mmio.force-legacy=false",
        "-device", "virtio-rng-device", "-rtc", "base=utc",
        "-drive", f"if=none,id=root,format=raw,cache=writeback,file={esc(disk)}",
        "-device", "virtio-blk-device,drive=root",
    ]
    if network:
        command.extend(["-netdev", "user,id=net0", "-device", "virtio-net-device,netdev=net0"])
    else:
        command.extend(["-nic", "none"])
    return command


def run_session(qemu: str, rom: Path, disk: Path, memory: int, log_path: Path, commands, timeout: int, cpu: str) -> float:
    cmd = board_cmd(qemu, rom, disk, memory, cpu)
    t0 = time.monotonic()
    with log_path.open("w", encoding="utf-8") as log:
        with pexpect.spawn(cmd[0], cmd[1:], encoding="utf-8", codec_errors="replace",
                           timeout=timeout, echo=False) as vm:
            vm.logfile_read = log
            try:
                vm.expect_exact(PROMPT)
                boot_secs = time.monotonic() - t0
                for stmt, expect_line in commands:
                    vm.sendline(stmt)
                    vm.expect_exact(PROMPT)
                    out = vm.before.replace("\r", "")
                    vm.sendline("echo __rc__$?")
                    vm.expect(r"(?m)^__rc__(\d+)\r*$")
                    rc = vm.match[1]
                    if rc != "0":
                        raise RuntimeError(f"{stmt!r} exited {rc}: {out!r}")
                    if expect_line is not None and not any(expect_line in ln for ln in out.splitlines()):
                        raise RuntimeError(f"{stmt!r} missing {expect_line!r} in {out!r}")
                    vm.expect_exact(PROMPT)
                vm.sendline("exit")
                vm.expect_exact("Syncing & powering off.")
                vm.expect(pexpect.EOF)
                vm.close()
                if vm.exitstatus != 0:
                    raise RuntimeError(f"unexpected QEMU exitstatus {vm.exitstatus}")
                return boot_secs
            except (pexpect.EOF, pexpect.TIMEOUT) as e:
                tail = (vm.before or "")[-1500:]
                raise RuntimeError(f"{log_path.name} ({memory} MiB): {type(e).__name__}: {tail!r}") from e


def verify_ram(qemu: str, rom: Path, base_disk: Path, memory: int, ev_dir: Path, timeout: int, cpu: str) -> str:
    ev_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=f"arm64-{memory}-", dir="/tmp") as td:
        disk = Path(td) / "rootfs.ext2"
        shutil.copy2(base_disk, disk)
        t1 = run_session(qemu, rom, disk, memory, ev_dir / "boot1.log", [
            ("uname -a", "aarch64"),
            ("vm-status", "MemTotal:"),
            ("echo arm64-rust | wc -c", "11"),
            ("dpkg -i /var/cache/apt/archives/hello-resolute_2.10-1_arm64.deb && hello && dpkg -l", "Hello, world!"),
            ("echo persist-ok > /root/note && sync", None),
        ], timeout, cpu)
        t2 = run_session(qemu, rom, disk, memory, ev_dir / "boot2.log", [
            ("cat /root/note", "persist-ok"),
            ("hello", "Hello, world!"),
            ("dpkg -P hello-resolute && dpkg --audit", "Purging hello-resolute"),
        ], timeout, cpu)
        res = subprocess.run(["e2fsck", "-fn", str(disk)], capture_output=True, text=True)
        (ev_dir / "e2fsck.log").write_text(f"rc={res.returncode}\n{res.stdout}\n{res.stderr}\n")
        if res.returncode != 0:
            raise RuntimeError(f"e2fsck -fn failed at {memory} MiB (rc={res.returncode}): {res.stdout} {res.stderr}")
    return f"PASS ARM64 EL0 virt-10.0 {memory} MiB: boot1={t1:.2f}s boot2={t2:.2f}s, dpkg -i/-P + persist + PSCI exit 0 + e2fsck clean"


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--rom", default="/work/13-ARM64内核与EL0用户态/build/resolute-arm64-v02.rom", type=Path)
    ap.add_argument("--disk", default="/work/13-ARM64内核与EL0用户态/build/rootfs.ext2", type=Path)
    ap.add_argument("--evidence", default="/work/13-ARM64内核与EL0用户态/evidence", type=Path)
    ap.add_argument("--qemu", default=os.environ.get("QEMU_SYSTEM_AARCH64", "qemu-system-aarch64"))
    ap.add_argument("--cpu", default="cortex-a53")
    ap.add_argument("--timeout", default=45, type=int)
    args = ap.parse_args()

    base_sha = sha256_file(args.disk)
    summary = [
        f"rom sha256: {sha256_file(args.rom)} ({args.rom.stat().st_size} bytes)",
        f"base rootfs.ext2 sha256: {base_sha} ({args.disk.stat().st_size} bytes)",
    ]
    for mem in (8, 16):
        msg = verify_ram(args.qemu, args.rom, args.disk, mem, args.evidence / f"arm64-boot-{mem}m", args.timeout, args.cpu)
        print(msg, flush=True)
        summary.append(msg)

    assert sha256_file(args.disk) == base_sha
    (args.evidence / "arm64-summary.log").write_text("\n".join(summary) + "\n")


if __name__ == "__main__":
    main()
