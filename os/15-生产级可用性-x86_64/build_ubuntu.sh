#!/usr/bin/env bash
set -euo pipefail
UX=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(dirname "$UX")
U="$ROOT/12-Rust包管理与用户态"
DEST=${1:?usage: build_v20.sh NEW_DIRECTORY}
TMP=$(mktemp -d)
trap 'rm -rf -- "$TMP"' EXIT
if [[ -n "${RESOLUTE_X86_BOOT_STAGE:-}" ]]; then
    BOOT=$RESOLUTE_X86_BOOT_STAGE
else
    BOOT="$TMP/boot"
    bash "$U/build_pure_rust_kernel.sh" --compat-stage "$BOOT"
fi
if [[ -n "${RESOLUTE_X86_UX_BIN:-}" ]]; then
    BIN=$RESOLUTE_X86_UX_BIN
else
    BIN="$TMP/bin"
    bash "$UX/build_userspace.sh" "$BIN"
fi
if [[ -n "${RESOLUTE_X86_YASH_BIN:-}" ]]; then
    YASH=$RESOLUTE_X86_YASH_BIN
else
    YASH="$TMP/yash3"
    bash "$UX/build_yash.sh" "$YASH"
fi
python3 "$UX/overlay_ubuntu.py" "${RESOLUTE_UBUNTU_CHECKPOINT:-$ROOT/resolute-ubuntu-x86_64}" \
    "$BOOT" "$BIN" "$YASH" "$DEST"
