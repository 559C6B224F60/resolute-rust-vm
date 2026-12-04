#!/bin/bash
set -euo pipefail
umask 022
export LC_ALL=C RUSTUP_TOOLCHAIN=nightly-2026-07-21
export RESOLUTE_TERMINAL_KERNEL=1
here=$(cd -- "$(dirname -- "$0")" && pwd)
project=$(cd -- "$here/../.." && pwd)
export PATH="/opt/cargo/bin:$PATH"
export RUSTUP_HOME=${RUSTUP_HOME:-/opt/rustup} CARGO_HOME=${CARGO_HOME:-/opt/cargo}
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
out=${1:?probe output directory}
mkdir -p "$out"
boot_src=$work/src
kernel=$work/asterinas
export VDSO_LIBRARY_DIR=$work/deps/linux_vdso
mkdir -p "$kernel" "$VDSO_LIBRARY_DIR"
sh "$project/11-深层内核与超轻量x86/prepare_x86_source.sh" "$boot_src"
tar xf "$boot_src/kernel/asterinas-0.19.0.tar.gz" --strip-components=1 -C "$kernel"
for dep in smoltcp inherit-methods-macro; do
    mkdir -p "$work/deps/$dep"
    tar xf "$boot_src/kernel/deps/$dep.tgz" --strip-components=1 -C "$work/deps/$dep"
done
patch --batch -d "$work/deps/smoltcp" -p1 < "$boot_src/kernel/deps/smoltcp-docs.patch"
for patch_file in "$boot_src"/kernel/*.patch; do
    patch --batch -d "$kernel" -p1 < "$patch_file"
done
patch --batch -d "$kernel" -p1 < "$here/renameat-arm64.patch"
patch --batch -d "$kernel" -p1 < "$here/hvf-arm64.patch"
patch --batch -d "$kernel" -p1 < "$here/pan-arm64.patch"
patch --batch -d "$kernel" -p1 < "$here/adaptive-block-cache-arm64.patch"
python3 "$boot_src/kernel/configure.py" "$kernel"
cp "$kernel/osdk/src/base_crate/aarch64.ld.template" "$kernel/resolute-boot/aarch64.ld"
linker="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
rustc --edition 2024 --target aarch64-unknown-none-softfloat --crate-type lib --emit=obj \
    -C opt-level=s -C panic=abort -C relocation-model=pic "$here/vdso.rs" -o "$work/vdso.o"
"$linker" -flavor gnu -shared -Bsymbolic --hash-style=both -soname linux-vdso.so.1 \
    -z max-page-size=4096 --version-script "$here/version.map" -T "$here/layout.ld" \
    -o "$VDSO_LIBRARY_DIR/vdso_aarch64.so" "$work/vdso.o"
sigreturn=$(readelf --dyn-syms -W "$VDSO_LIBRARY_DIR/vdso_aarch64.so" | awk '/__kernel_rt_sigreturn/ {print "0x"$2}')
test -n "$sigreturn"
sed -i "s/target_arch = \"aarch64\" => 0x538,/target_arch = \"aarch64\" => $sigreturn,/" "$kernel/kernel/core/src/vdso.rs"
cp "$VDSO_LIBRARY_DIR/vdso_aarch64.so" "$out/"
export RUSTFLAGS="-C link-arg=-T$kernel/resolute-boot/aarch64.ld -C relocation-model=static -C relro-level=off -C force-unwind-tables=yes --check-cfg cfg(ktest)"
export CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
(cd "$kernel" && cargo build -p resolute-boot --target aarch64-unknown-none-softfloat --release \
    -Zbuild-std=core,alloc,compiler_builtins -Zbuild-std-features=compiler-builtins-mem)
elf="$kernel/target/aarch64-unknown-none-softfloat/release/resolute-boot"
cp "$elf" "$out/kernel.elf"
"${LLVM_OBJCOPY:-/usr/lib/llvm-22/bin/llvm-objcopy}" -O binary "$elf" "$out/resolute-arm64-kernel"
readelf -h "$elf" | grep -E 'Machine:|Entry point'
sha256sum "$out/resolute-arm64-kernel" "$out/vdso_aarch64.so"
