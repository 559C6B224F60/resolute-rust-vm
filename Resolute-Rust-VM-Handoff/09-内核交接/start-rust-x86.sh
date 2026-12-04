#!/bin/sh
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
if [ "$#" -gt 1 ]; then
    echo "Usage: sh start-rust-x86.sh [state-directory]" >&2
    exit 2
fi
state=${1:-"$here/state"}
python3 - "$here/../Resolute-Rust-VM-0.7.zip" "$state" <<'PY'
import os
from pathlib import Path
import shutil
import sys
import tempfile
from zipfile import ZipFile

archive, target = Path(sys.argv[1]), Path(sys.argv[2])
target.mkdir(parents=True, exist_ok=True)
with ZipFile(archive) as source:
    for name in ("resolute-kernel", "resolute-rust.qcow2"):
        installed = target / name
        if installed.exists():
            continue
        with tempfile.TemporaryDirectory(prefix=".resolute-extract-", dir=target) as stage:
            staged = Path(stage) / name
            with source.open(name) as original, staged.open("wb") as output:
                shutil.copyfileobj(original, output)
            try:
                os.link(staged, installed)
            except FileExistsError:
                pass  # Another invocation finished installation first.
PY
exec python3 "$here/guest-loader/boot_disk.py" \
    --rom "$here/evidence/q35-rust-board/bios.bin" --kernel "$state/resolute-kernel" \
    --disk "$state/resolute-rust.qcow2" --write-disk
