#!/usr/bin/env python3
"""Run a command through the guest console and await disk sync and poweroff."""

from contextlib import nullcontext
import os
import re
import secrets
import selectors
import shlex
import signal
import subprocess
import sys
import termios
import time
import tty

from share_bridge import share


PROMPT = b"resolute# "


def forward_console(proc, ready):
    """Relay the console after the bridge variables have reached the guest."""
    fd = sys.stdin.fileno()
    original = termios.tcgetattr(fd) if os.isatty(fd) else None
    try:
        if original is not None:
            tty.setraw(fd)
        ready.register(fd, selectors.EVENT_READ)
        while True:
            for event, _ in ready.select():
                if event.fileobj == fd:
                    data = os.read(fd, 16384)
                    if not data:
                        ready.unregister(fd)
                        proc.stdin.close()
                    else:
                        proc.stdin.write(data)
                        proc.stdin.flush()
                else:
                    data = os.read(proc.stdout.fileno(), 16384)
                    if not data:
                        return proc.wait()
                    emit(data)
    finally:
        if original is not None:
            termios.tcsetattr(fd, termios.TCSADRAIN, original)


def run(qemu, command, timeout, bridge):
    token = secrets.token_hex(16)
    marker = re.compile(rb"\r?\n" + token.encode() + rb" ([0-9]{1,3})\r?\n")
    # Keep the marker separate from its value so terminal echo cannot match it.
    script = b""
    if command:
        script = (
            f" /bin/sh -c {shlex.quote(command)} </dev/null; "
            f"printf '\\n%s %s\\n' '{token}' \"$?\"; exit\n"
        ).encode()
    if len(script) > 1000 or b"\0" in script or b"\r" in script or b"\n" in script[:-1]:
        raise ValueError("--run requires a single command line of at most 900 bytes")

    with subprocess.Popen(qemu, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          start_new_session=True) as proc, selectors.DefaultSelector() as ready:
        try:
            ready.register(proc.stdout, selectors.EVENT_READ)
            boot_deadline = time.monotonic() + 20
            deadline = boot_deadline
            phase = "boot"
            pending = b""
            status = None
            while ready.select(max(0, deadline - time.monotonic())):
                chunk = os.read(proc.stdout.fileno(), 16384)
                if not chunk:
                    break
                pending += chunk
                if phase in {"boot", "bridge"}:
                    if PROMPT not in pending:
                        pending = pending[-128:]
                        continue
                    if phase == "boot" and bridge:
                        port, token = bridge
                        # Keep this ephemeral credential out of both history files.
                        # Both shells omit commands that start with a space.
                        setup = f" export RESOLUTE_SHARE_PORT={port} RESOLUTE_SHARE_TOKEN={token}\n"
                        proc.stdin.write(setup.encode())
                        proc.stdin.flush()
                        pending = b""
                        phase = "bridge"
                        continue
                    if not script:
                        emit(PROMPT)
                        return forward_console(proc, ready)
                    proc.stdin.write(script)
                    proc.stdin.flush()
                    pending = b""
                    phase = "echo"
                    deadline = time.monotonic() + timeout
                elif phase in {"echo", "output"}:
                    # Discard the serial line editor's echo of the submitted script.
                    if phase == "echo":
                        _, separator, remainder = pending.partition(b"\n")
                        if not separator:
                            if len(pending) > 8192:
                                raise RuntimeError("unterminated console echo")
                            continue
                        pending = remainder
                        phase = "output"
                    match = marker.search(pending)
                    if match:
                        emit(pending[:match.start()] + b"\n")
                        status = int(match[1])
                        phase = "shutdown"
                        deadline = time.monotonic() + 20
                    elif len(pending) > 128:
                        emit(pending[:-128])
                        pending = pending[-128:]
            if status is None:
                if phase == "output":
                    emit(pending)
                raise RuntimeError(f"guest stopped responding during {phase}")
            if proc.wait(timeout=max(0, deadline - time.monotonic())) != 0:
                raise RuntimeError("QEMU failed during guest shutdown")
            return status
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()


def emit(data):
    sys.stdout.buffer.write(data)
    sys.stdout.buffer.flush()


def interrupt(_signum, _frame):
    raise KeyboardInterrupt


def main():
    signal.signal(signal.SIGTERM, interrupt)
    signal.signal(signal.SIGHUP, interrupt)
    try:
        timeout = int(os.environ.get("VM_RUN_TIMEOUT", "300"))
        if timeout <= 0:
            raise ValueError("VM_RUN_TIMEOUT must be positive")
        directory = os.environ.get("VM_SHARE")
        with (share(directory) if directory else nullcontext()) as bridge:
            return run(sys.argv[1:], os.environ.get("VM_RUN"), timeout, bridge)
    except KeyboardInterrupt:
        return 130
    except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired) as exc:
        print(f"Resolute --run: {exc}", file=sys.stderr)
        return 125


if __name__ == "__main__":
    sys.exit(main())
