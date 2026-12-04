#!/bin/sh
set -eu
DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
exec sh "$DIR/Resolute-Rust-VM-Handoff/15-生产级可用性-x86_64/launch.sh" pure-rust "$DIR" "$@"
