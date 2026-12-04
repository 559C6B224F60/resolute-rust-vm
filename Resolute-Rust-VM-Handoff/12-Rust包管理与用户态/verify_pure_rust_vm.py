#!/usr/bin/env python3
"""Verify 100% pure-Rust zero-libc x86-64 micro-image via bios.bin at 24 & 16 MiB (+ 12 MiB probe)."""
import argparse
import hashlib
import os
from pathlib import Path
import struct
import subprocess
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


def board_cmd(rom: Path, disk: Path, kernel: Path, memory: int) -> list[str]:
    esc = lambda p: str(p.resolve()).replace(",", ",,")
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
        "-drive", f"if=none,id=root,format=qcow2,file={esc(disk)}",
        "-device", "virtio-blk-pci,drive=root,disable-legacy=on,queue-size=64,num-queues=1,"
                   "discard=off,write-zeroes=off,event_idx=off,indirect_desc=off,queue_reset=off",
        "-device", "virtio-rng-pci,disable-legacy=on",
        "-device", "virtio-serial-pci,disable-legacy=on",
        "-chardev", "null,id=quiet",
        "-device", "virtconsole,chardev=quiet",
    ]


def run_session(rom: Path, kernel: Path, disk: Path, memory: int, log_path: Path, commands, timeout: int) -> float:
    cmd = board_cmd(rom, disk, kernel, memory)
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
                vm.expect_exact("Syncing virtual disk. Powering off.")
                vm.expect(pexpect.EOF)
                vm.close()
                if vm.exitstatus != 33:
                    raise RuntimeError(f"unexpected QEMU exitstatus {vm.exitstatus}")
                return boot_secs
            except (pexpect.EOF, pexpect.TIMEOUT) as e:
                tail = (vm.before or "")[-1500:]
                raise RuntimeError(f"{log_path.name} ({memory} MiB): {type(e).__name__}: {tail!r}") from e


def e2fsck_qcow2_p2(disk: Path, tmp_dir: Path, log_path: Path):
    raw_img = tmp_dir / "disk.raw"
    subprocess.run(["qemu-img", "convert", "-f", "qcow2", "-O", "raw", str(disk), str(raw_img)], check=True)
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
    with tempfile.TemporaryDirectory(prefix=f"pure-{memory}-", dir="/tmp") as td:
        tpath = Path(td)
        overlay = tpath / "test.qcow2"
        subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2",
                        "-b", str(base_disk.resolve()), str(overlay)], check=True)
        t1 = run_session(rom, kernel, overlay, memory, ev_dir / "boot1.log", [
            ("vm-status", "Ubuntu 26.04 LTS"),
            ("echo pure-rust | wc -c", "10"),
            ("dpkg -i /var/cache/apt/archives/hello-resolute_2.10-1_amd64.deb && hello && dpkg -l", "Hello, world!"),
            (f"echo pure-ok-{memory} > /root/pure-persist && sync", None),
        ], timeout)
        t2 = run_session(rom, kernel, overlay, memory, ev_dir / "boot2.log", [
            ("cat /root/pure-persist", f"pure-ok-{memory}"),
            ("hello", "Hello, world!"),
            ("dpkg -P hello-resolute && dpkg --audit", "Purging hello-resolute"),
        ], timeout)
        e2fsck_qcow2_p2(overlay, tpath, ev_dir / "e2fsck.log")
    return f"PASS pure-rust q35 {memory} MiB: boot1={t1:.2f}s boot2={t2:.2f}s, dpkg -i/-P + persist + e2fsck clean"


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--dist", default="/work/resolute-pure-rust-x86_64", type=Path)
    ap.add_argument("--evidence", default="/work/12-Rust包管理与用户态/evidence", type=Path)
    ap.add_argument("--timeout", default=60, type=int)
    args = ap.parse_args()

    rom = args.dist / "bios.bin"
    kernel = args.dist / "resolute-kernel"
    disk = args.dist / "resolute-pure-rust.qcow2"
    base_sha = sha256_file(disk)

    summary = [
        f"pure-rust disk sha256: {base_sha} ({disk.stat().st_size} bytes)",
    ]
    for mem in (24, 16):
        msg = test_memory(rom, kernel, disk, mem, args.evidence / f"pure-rust-boot-{mem}", args.timeout)
        print(msg, flush=True)
        summary.append(msg)

    try:
        msg12 = test_memory(rom, kernel, disk, 12, args.evidence / "pure-rust-boot-12-probe", 40)
        print(f"PROBE 12 MiB: {msg12}", flush=True)
        summary.append(f"PROBE 12 MiB: {msg12}")
    except Exception as e:
        line = f"PROBE 12 MiB: floor reached ({type(e).__name__}: {str(e).splitlines()[0][:180]})"
        print(line, flush=True)
        summary.append(line)

    assert sha256_file(disk) == base_sha
    (args.evidence / "pure-rust-summary.log").write_text("\n".join(summary) + "\n")


if __name__ == "__main__":
    main()
