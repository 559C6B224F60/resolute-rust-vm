#!/bin/sh
set -eu
export LC_ALL=C
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
root=$(dirname "$here")
legacy="$root/06-独立构建试验"
src=${1:?usage: prepare_x86_source.sh NEW_SOURCE_DIRECTORY}

mkdir -- "$src"
unzip -q "$root/Resolute-Rust-VM-0.7.zip" -d "$src"
for patch_file in "$legacy/patches/build-permissions.patch" \
    "$legacy/patches/direct-kernel-architecture.patch" "$here/patches/vdso-no-global-asm.patch"
do
    patch --batch -d "$src" -p1 < "$patch_file"
done
cp "$legacy/kernel/fallible-user-task.patch" "$src/kernel/"
# The newer patches replace three earlier implementations. In particular,
# mixing absolute registration paths with relative metadata prevents boot.
rm -- "$src/kernel/execfn.patch" "$src/kernel/small-vm-block-pool.patch" \
    "$src/kernel/component-directory.patch"
for patch_file in "$here"/patches/*.patch; do
    case "${patch_file##*/}" in vdso-no-global-asm.patch) continue ;; esac
    cp "$patch_file" "$src/kernel/z-${patch_file##*/}"
done
# The pinned compiler treats this memcpy tuning hint as unstable.
# Keep the kernel target features on their supported defaults.
sed -i 's/ -C target-feature=+ermsb//' "$src/kernel/build.sh"
