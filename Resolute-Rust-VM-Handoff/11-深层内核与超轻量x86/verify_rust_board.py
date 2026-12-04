#!/usr/bin/env python3
"""Verify self-owned 64 KiB pure-Rust bios.bin booting resolute-v09-x86_64 at 48 / 32 / 24 MiB."""
import argparse
import hashlib
from pathlib import Path
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import time

import pexpect

PROMPT = "resolute# "


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while chunk := f.read(1024 * 1024):
            h.update(chunk)
    return h.hexdigest()


def board_cmd(rom: Path, disk: Path, kernel: Path, memory: int, snapshot: bool) -> list[str]:
    esc = lambda p: str(p.resolve()).replace(",", ",,")
    root = f"if=none,id=root,format=qcow2,file={esc(disk)}"
    if snapshot:
        root += ",snapshot=on"
    return [
        os.environ.get("QEMU", "qemu-system-x86_64"),
        "-machine", "q35",
        "-global", "apic.vapic=off",
        "-accel", "tcg",
        "-cpu", "max",
        "-smp", "1",
        "-m", str(memory),
        "-nodefaults", "-no-user-config", "-display", "none", "-vga", "none", "-nic", "none",
        "-no-reboot", "-monitor", "none", "-serial", "stdio",
        "-bios", str(rom),
        "-fw_cfg", f"name=opt/resolute/kernel,file={esc(kernel)}",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=4",
        "-drive", root,
        "-device", "virtio-blk-pci,drive=root,disable-legacy=on,queue-size=64,num-queues=1,"
                   "discard=off,write-zeroes=off,event_idx=off,indirect_desc=off,queue_reset=off",
        "-device", "virtio-rng-pci,disable-legacy=on",
        "-device", "virtio-serial-pci,disable-legacy=on",
        "-chardev", "null,id=quiet",
        "-device", "virtconsole,chardev=quiet",
    ]


def run_session(rom: Path, kernel: Path, disk: Path, memory: int, log_path: Path, commands, timeout: int):
    cmd = board_cmd(rom, disk, kernel, memory, snapshot=False)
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
                    vm.sendline('echo __rc__$?')
                    vm.expect(r"(?m)^__rc__(\d+)\r*$")
                    rc = vm.match[1]
                    if rc != "0":
                        raise RuntimeError(f"{stmt!r} exited {rc}: {out!r}")
                    if expect_line is not None and not any(expect_line in ln for ln in out.splitlines()):
                        raise RuntimeError(f"{stmt!r} missing {expect_line!r} in {out!r}")
                    vm.expect_exact(PROMPT)
                vm.sendline("exit")
                vm.expect_exact("Syncing virtual disk. Powering off.")
                vm.expect(pexpect.EOF)
                vm.close()
                if vm.exitstatus != 33:
                    raise RuntimeError(f"unexpected QEMU shutdown status {vm.exitstatus}")
                return boot_secs
            except (pexpect.EOF, pexpect.TIMEOUT) as e:
                tail = (vm.before or "")[-1500:]
                raise RuntimeError(f"{log_path.name} ({memory} MiB): {type(e).__name__}: {tail!r}") from e


def e2fsck_qcow2_p2(disk: Path, tmp_dir: Path, log_path: Path):
    raw_img = tmp_dir / "disk.raw"
    subprocess.run(["qemu-img", "convert", "-f", "qcow2", "-O", "raw",
                    str(disk), str(raw_img)], check=True)
    with raw_img.open("rb") as f:
        f.seek(1024 + 128 + 32)
        first_lba, last_lba = struct.unpack("<QQ", f.read(16))
    count = last_lba - first_lba + 1
    p2 = tmp_dir / "p2.ext2"
    subprocess.run(["dd", f"if={raw_img}", f"of={p2}", "bs=512",
                    f"skip={first_lba}", f"count={count}", "conv=sparse", "status=none"], check=True)
    raw_img.unlink(missing_ok=True)
    res = subprocess.run(["e2fsck", "-fn", str(p2)], capture_output=True, text=True)
    log_path.write_text(f"first_lba={first_lba} count={count} rc={res.returncode}\n{res.stdout}\n{res.stderr}\n")
    p2.unlink(missing_ok=True)
    if res.returncode != 0:
        raise RuntimeError(f"e2fsck failed (rc={res.returncode}): {res.stdout} {res.stderr}")


def test_memory(rom: Path, kernel: Path, base_disk: Path, memory: int, ev_dir: Path, timeout: int) -> str:
    ev_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=f"rb-{memory}-", dir="/tmp") as td:
        tpath = Path(td)
        overlay = tpath / "test.qcow2"
        subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2",
                        "-b", str(base_disk.resolve()), str(overlay)], check=True)
        t1 = run_session(rom, kernel, overlay, memory, ev_dir / "first-serial.log", [
            ("test -d /proc/1", None),
            ("vm-status", "Ubuntu 26.04 LTS"),
            ("printf tiny | wc -c", "4"),
            ("/usr/local/bin/resolute-dpkg -i /var/cache/apt/archives/hello_2.10-5build1_amd64.deb && hello && dpkg-query -W hello", "Hello, world!"),
            ("/usr/local/bin/resolute-dpkg -P hello && /usr/local/bin/resolute-dpkg --audit", None),
            (f"echo board-ok-{memory} > /root/board-persist && sync", None),
        ], timeout)
        t2 = run_session(rom, kernel, overlay, memory, ev_dir / "reboot-serial.log", [
            ("cat /root/board-persist", f"board-ok-{memory}"),
            ("/usr/local/bin/resolute-dpkg --audit", None),
        ], timeout)
        e2fsck_qcow2_p2(overlay, tpath, ev_dir / "e2fsck.log")
    subprocess.run(["qemu-img", "check", "-q", str(base_disk)], check=True)
    return f"PASS rust-bios q35 {memory} MiB: boot1={t1:.2f}s boot2={t2:.2f}s, pure-dpkg + persist + e2fsck clean"


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--dist", default="/work/resolute-v09-x86_64", type=Path)
    p.add_argument("--evidence", default="/work/11-深层内核与超轻量x86/evidence", type=Path)
    p.add_argument("--timeout", default=90, type=int)
    args = p.parse_args()

    rom = args.dist / "bios.bin"
    kernel = args.dist / "resolute-kernel"
    disk = args.dist / "resolute-rust.qcow2"
    base_sha = sha256_file(disk)

    summary = [
        f"bios.bin sha256: {sha256_file(rom)} ({rom.stat().st_size} bytes)",
        f"resolute-kernel sha256: {sha256_file(kernel)} ({kernel.stat().st_size} bytes)",
        f"resolute-rust.qcow2 sha256: {base_sha}",
    ]
    for mem in (48, 32, 24):
        msg = test_memory(rom, kernel, disk, mem, args.evidence / f"rust-board-{mem}", args.timeout)
        print(msg, flush=True)
        summary.append(msg)

    # Probe 20 MiB floor cleanly without failing the required 48/32/24 suite
    try:
        msg20 = test_memory(rom, kernel, disk, 20, args.evidence / "rust-board-20-probe", 45)
        print(f"PROBE 20 MiB: {msg20}", flush=True)
        summary.append(f"PROBE 20 MiB: {msg20}")
    except Exception as e:
        line = f"PROBE 20 MiB: floor reached ({type(e).__name__}: {str(e).splitlines()[0][:180]})"
        print(line, flush=True)
        summary.append(line)

    assert sha256_file(disk) == base_sha, "source disk mutated"
    (args.evidence / "rust-board-summary.log").write_text("\n".join(summary) + "\n")


if __name__ == "__main__":
    main()
