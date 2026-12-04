#!/usr/bin/env python3
"""Exercise the macOS launcher with controlled QEMU serial output."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time


ROOT = Path(__file__).resolve().parents[2]
FAKE_QEMU = """#!/usr/bin/env python3
import json, os, sys, time
from pathlib import Path

args = sys.argv[1:]
with open(os.environ["CALLS"], "a") as log:
    log.write(json.dumps([os.getpid(), args]) + "\\n")
chardev = args[args.index("-chardev") + 1]
if chardev.startswith("file,"):
    assert "-snapshot" in args
    assert "-S" not in args and "-qmp" not in args
    assert args[args.index("-accel") + 1] == "hvf"
    mode = os.environ["PROBE_MODE"]
    if mode == "crash":
        sys.exit(1)
    marker = "resolute# " if mode == "ready" else "running vm-init\\n"
    Path(chardev.split("path=", 1)[1].replace(",,", ",")).write_text(marker)
    time.sleep(20)
"""


def main():
    with tempfile.TemporaryDirectory(prefix="resolute-launcher,") as directory:
        work = Path(directory)
        (work / "uname").write_text(
            '#!/bin/sh\ncase "$1" in -s) echo Darwin ;; -m) echo arm64 ;; esac\n'
        )
        (work / "qemu").write_text(FAKE_QEMU)
        for name in ("uname", "qemu"):
            (work / name).chmod(0o755)
        for name in ("rootfs.ext2", "resolute-ubuntu-arm64.qcow2"):
            (work / name).touch()
        env = {k: v for k, v in os.environ.items() if not k.startswith(("VM_", "RESOLUTE_"))}
        env.update(
            PATH=f"{work}:{os.environ['PATH']}", QEMU_SYSTEM_AARCH64=str(work / "qemu"),
            RESOLUTE_DIST=str(work), CALLS=str(work / "calls"), TMPDIR=str(work),
        )
        for variant, mode, requested, expected in (
            ("pure", "ready", "auto", "hvf"),
            ("ubuntu", "ready", "auto", "hvf"),
            ("ubuntu", "hang", "auto", "tcg"),
            ("pure", "crash", "auto", "tcg"),
            ("pure", "hang", "hvf", "hvf"),
            ("ubuntu", "hang", "tcg", "tcg"),
        ):
            name = "start-macos-arm64" + ("-ubuntu.sh" if variant == "ubuntu" else ".sh")
            path = work / "calls"
            path.write_text("")
            start = time.monotonic()
            result = subprocess.run(
                ["sh", ROOT / name], env={**env, "PROBE_MODE": mode, "VM_ACCEL": requested},
                check=True, capture_output=True, text=True, timeout=10,
            )
            elapsed = time.monotonic() - start
            calls = [json.loads(line) for line in path.read_text().splitlines()]
            assert len(calls) == (2 if requested == "auto" else 1), calls
            args = calls[-1][1]
            assert args[args.index("-accel") + 1] == expected, args
            assert "stdio,id=guest,signal=off" in args and "-snapshot" not in args, args
            assert args[args.index("-rtc") + 1] == "base=utc", args
            assert "virtio-rng-device" in args, args
            assert ("Starting with QEMU TCG" in result.stderr) == (requested == "auto" and expected == "tcg")
            if len(calls) == 2:
                probe_pid, probe = calls[0]
                assert "-snapshot" in probe and "-S" not in probe, probe
                assert ("-bios" if variant == "pure" else "-kernel") in probe, probe
                try:
                    os.kill(probe_pid, 0)
                except ProcessLookupError:
                    pass
                else:
                    raise AssertionError(f"probe QEMU is still running ({probe_pid})")
            assert not list(work.glob("resolute-hvf.*"))
            if mode == "hang" and requested == "auto":
                assert 2.8 <= elapsed < 8, elapsed
            else:
                assert elapsed < 2.8, elapsed
            print(f"PASS {variant:6} {requested:4} {mode:5} → {expected} in {elapsed:.2f}s")
        result = subprocess.run(
            ["sh", ROOT / "start-macos-arm64-ubuntu.sh"], env={**env, "VM_SMP": "2", "VM_ACCEL": "tcg"},
            capture_output=True, text=True, timeout=10,
        )
        assert result.returncode == 0 and "Continuing with 1 vCPU" in result.stderr, result.stderr
        args = json.loads(path.read_text().splitlines()[-1])[1]
        assert args[args.index("-smp") + 1] == "1", args
        print("PASS Ubuntu ARM64 reports its single-vCPU limit")
        result = subprocess.run(
            ["sh", ROOT / "start-macos-arm64-ubuntu.sh"],
            env={**env, "VM_PORT": "8080:80", "VM_ACCEL": "tcg"},
            capture_output=True, text=True, timeout=10, check=True,
        )
        args = json.loads(path.read_text().splitlines()[-1])[1]
        assert "hostfwd=tcp:127.0.0.1:8080-:80" in args[args.index("-netdev") + 1], args
        print("PASS VM_PORT binds TCP forwarding on the host loopback")


if __name__ == "__main__":
    main()
