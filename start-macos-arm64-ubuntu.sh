#!/bin/sh
set -eu
DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
RESOLUTE_ARM64_IMAGE=ubuntu exec sh "$DIR/start-macos-arm64.sh" "$@"
