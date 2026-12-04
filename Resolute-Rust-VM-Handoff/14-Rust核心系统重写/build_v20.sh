#!/bin/bash
set -euo pipefail
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
export RESOLUTE_RUST_APT_DEFAULT=1
export RESOLUTE_TERMINAL_KERNEL=1
if [[ "${1:-}" == --legacy-rebuild ]]; then
    shift
    exec bash "$here/build_v10.sh" "$@"
fi
exec bash "$here/build_v10.sh" --ux-overlay "$@"
