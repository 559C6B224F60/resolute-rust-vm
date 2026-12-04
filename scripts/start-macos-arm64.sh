#!/bin/sh
set -eu
DIR=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
exec sh "$DIR/start-macos-arm64.sh" "$@"
