#!/bin/bash
set -euo pipefail
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
export RESOLUTE_RUST_APT_DEFAULT=1
exec bash "$here/build_v10.sh" "$@"
