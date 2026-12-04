#!/usr/bin/env python3
"""Run 5 cold-boot benchmarks and host RSS checks on the 3 macOS native QEMU launchers."""
import os
from pathlib import Path
import pty
import select
import statistics
import subprocess
import time

ROOT = Path("/Users/mac/Documents/Antigravity/Rust VM")
OUT_LOG = ROOT / "Resolute-Rust-VM-Handoff/11-深层内核与超轻量x86/evidence/macos-benchmarks.log"


def qemu_rss_kb(sh_pid: int) -> int:
    # Return RSS of child qemu-system-* process (or shell itself if exec'd)
    out = subprocess.check_output(["ps", "-eo", "pid=,ppid=,rss=,comm="], text=True)
    for line in out.splitlines():
        parts = line.split(None, 3)
        if len(parts) == 4:
            pid, ppid, rss, comm = parts
            if (int(pid) == sh_pid or int(ppid) == sh_pid) and "qemu" in comm:
                return int(rss)
    return 0


def run_once(script: Path, env_extra: dict[str, str], check_cmd: bytes, expect_out: bytes, timeout: float = 30.0):
    master, slave = pty.openpty()
    env = dict(os.environ, **env_extra)
    t0 = time.monotonic()
    proc = subprocess.Popen(
        ["sh", str(script)],
        stdin=slave,
        stdout=slave,
        stderr=subprocess.STDOUT,
        env=env,
        close_fds=True,
    )
    os.close(slave)
    buf = bytearray()
    boot_t = None
    rss_kb = 0
    stage = 0
    deadline = t0 + timeout
    try:
        while time.monotonic() < deadline:
            r, _, _ = select.select([master], [], [], 0.1)
            if master in r:
                try:
                    chunk = os.read(master, 4096)
                except OSError:
                    break
                if not chunk:
                    break
                buf.extend(chunk)
                if stage == 0 and b"resolute# " in buf:
                    boot_t = time.monotonic() - t0
                    rss_kb = qemu_rss_kb(proc.pid)
                    buf.clear()
                    os.write(master, check_cmd + b"\n")
                    stage = 1
                elif stage == 1 and expect_out in buf and b"resolute# " in buf.split(expect_out, 1)[1]:
                    rss_kb = max(rss_kb, qemu_rss_kb(proc.pid))
                    buf.clear()
                    os.write(master, b"exit\n")
                    stage = 2
            elif proc.poll() is not None:
                break
        rc = proc.wait(timeout=10)
    finally:
        try:
            os.close(master)
        except OSError:
            pass
    if stage != 2 or rc != 0 or boot_t is None:
        raise RuntimeError(f"{script.name} failed stage={stage} rc={rc} tail={bytes(buf[-800:])!r}")
    return boot_t, rss_kb


def main():
    cases = [
        (
            "x86_64 Ubuntu 26.04 (rust-bios, 32 MiB, tcg)",
            ROOT / "start-macos-x86-ubuntu.sh",
            {"VM_BOOT": "rust-bios", "VM_RAM": "32", "VM_SNAPSHOT": "1", "VM_NET": "off"},
            b"vm-status && printf tiny | wc -c",
            b"4",
        ),
        (
            "x86_64 Pure-Rust Zero-Libc (rust-bios, 16 MiB, tcg)",
            ROOT / "start-macos-x86-pure-rust.sh",
            {"VM_BOOT": "rust-bios", "VM_RAM": "16", "VM_SNAPSHOT": "1"},
            b"vm-status && echo pure | wc -c",
            b"5",
        ),
        (
            "ARM64 EL0 Pure-Rust (virt-10.0, 8 MiB, tcg)",
            ROOT / "start-macos-arm64.sh",
            {"VM_RAM": "8", "VM_SNAPSHOT": "1", "VM_ACCEL": "tcg", "VM_CPU": "cortex-a53"},
            b"uname -a && dpkg -i /var/cache/apt/archives/hello-resolute_2.10-1_arm64.deb && hello",
            b"Hello, world!",
        ),
        (
            "ARM64 EL0 Pure-Rust (virt-10.0, 8 MiB, Apple HVF host)",
            ROOT / "start-macos-arm64.sh",
            {"VM_RAM": "8", "VM_SNAPSHOT": "1", "VM_ACCEL": "hvf", "VM_CPU": "host"},
            b"uname -a && dpkg -i /var/cache/apt/archives/hello-resolute_2.10-1_arm64.deb && hello",
            b"Hello, world!",
        ),
    ]

    lines = []
    q_x86 = subprocess.check_output(["/opt/homebrew/bin/qemu-system-x86_64", "--version"], text=True).splitlines()[0]
    q_arm = subprocess.check_output(["/opt/homebrew/bin/qemu-system-aarch64", "--version"], text=True).splitlines()[0]
    lines.append(f"Host x86 QEMU: {q_x86}")
    lines.append(f"Host arm64 QEMU: {q_arm}")

    for label, script, env, cmd, exp in cases:
        times = []
        rss_list = []
        for i in range(5):
            bt, rss = run_once(script, env, cmd, exp)
            times.append(bt)
            rss_list.append(rss)
        med_t = statistics.median(times)
        med_rss_mib = statistics.median(rss_list) / 1024.0
        row = (
            f"{label}: median_boot={med_t:.2f}s (runs={[round(x, 2) for x in times]}), "
            f"median_rss={med_rss_mib:.1f} MiB (rss_kb={rss_list})"
        )
        print(row, flush=True)
        lines.append(row)

    OUT_LOG.write_text("\n".join(lines) + "\n")
    print(f"Saved benchmarks to {OUT_LOG}")


if __name__ == "__main__":
    main()
