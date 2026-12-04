#!/bin/sh
# Restore large upstream build inputs (excluded from Git) for full from-source rebuilds.
set -eu
DIR=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$DIR"

fetch_check() {
    url=$1
    dest=$2
    sha=$3
    if [ -f "$dest" ]; then
        if command -v shasum >/dev/null 2>&1; then
            printf '%s  %s\n' "$sha" "$dest" | shasum -a 256 -c - >/dev/null 2>&1 && return 0
        else
            printf '%s  %s\n' "$sha" "$dest" | sha256sum -c - >/dev/null 2>&1 && return 0
        fi
    fi
    mkdir -p "$(dirname "$dest")"
    printf 'Downloading %s...\n' "$dest"
    curl -fL --retry 3 -o "$dest" "$url"
    if command -v shasum >/dev/null 2>&1; then
        printf '%s  %s\n' "$sha" "$dest" | shasum -a 256 -c -
    else
        printf '%s  %s\n' "$sha" "$dest" | sha256sum -c -
    fi
}

fetch_check \
    "https://github.com/559C6B224F60/resolute-rust-vm/releases/download/v0.7.0/Resolute-Rust-VM-0.7.zip" \
    "os/Resolute-Rust-VM-0.7.zip" \
    "c7f023b3b97b4c025d8827651150087a4e4e73df9b5a69bc9deaa66a4edcb810"

echo "Build inputs restored. For ubuntu-base tarballs & mirror fixtures, extract them from release m4-integrated-2026-12-03 into tests/suites/."
