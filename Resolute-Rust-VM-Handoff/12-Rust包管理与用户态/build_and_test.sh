#!/bin/sh
set -eu
export LC_ALL=C
export PATH="/opt/cargo/bin:$PATH"
export RUSTUP_HOME=/opt/rustup
export CARGO_HOME=/opt/cargo
export RUSTUP_TOOLCHAIN=nightly-2026-07-21

ROOT=/work
U=$ROOT/"12-Rust包管理与用户态"
OUT=$U/bin
EV=$U/evidence
mkdir -p "$OUT" "$EV"

TMP=/tmp/u-build
rm -rf "$TMP"
mkdir -p "$TMP/dpkg-build/.cargo" "$TMP/target"

echo "=== 1. Build & test resolute-dpkg-query ==="
cargo build --manifest-path "$U/resolute-dpkg-query/Cargo.toml" \
    --offline --release --target x86_64-unknown-linux-musl --target-dir "$TMP/target"
cp "$TMP/target/x86_64-unknown-linux-musl/release/dpkg-query" "$OUT/resolute-dpkg-query"
python3 -B "$U/test_dpkg_query_parity.py" --candidate "$OUT/resolute-dpkg-query" > "$EV/dpkg-query-parity.log"
cat "$EV/dpkg-query-parity.log"

echo "=== 2. Build & test resolute-dpkg ==="
unzip -p "$ROOT/Resolute-Rust-VM-0.7.zip" userspace/deb-stream-vendor.tar.gz | tar xz -C "$TMP/dpkg-build"
cp -R "$U/resolute-dpkg/." "$TMP/dpkg-build/"
cat > "$TMP/dpkg-build/.cargo/config.toml" <<'TOML'
[source.crates-io]
replace-with = "vendored"
[source.vendored]
directory = "vendor"
TOML
(cd "$TMP/dpkg-build" && cargo build --locked --offline --release --target x86_64-unknown-linux-musl --target-dir "$TMP/target")
cp "$TMP/target/x86_64-unknown-linux-musl/release/dpkg" "$OUT/resolute-dpkg"
python3 -B "$U/test_dpkg_tx.py" --dpkg "$OUT/resolute-dpkg" > "$EV/dpkg-tx.log"
cat "$EV/dpkg-tx.log"

echo "=== 3. Build & test #![no_std] zero-libc binaries (vm-init, resolute-rescue, resolute-corebox, resolute-dpkg-pure) ==="
RT_LD="$U/resolute-os-rt/user-x86_64.ld"
for pkg_bin in "vm-init:vm-init" "resolute-rescue:resolute-rescue" "resolute-corebox:resolute-corebox" "resolute-dpkg-pure:resolute-dpkg-pure"; do
    pkg=${pkg_bin%%:*}
    bin=${pkg_bin#*:}
    RUSTFLAGS="-C link-arg=-T$RT_LD -C relocation-model=static -C panic=abort" \
        cargo build --manifest-path "$U/$pkg/Cargo.toml" \
        --offline --release --target x86_64-unknown-none --target-dir "$TMP/target"
    cp "$TMP/target/x86_64-unknown-none/release/$bin" "$OUT/$bin"
    echo "--- Inspect $bin ---"
    ls -lh "$OUT/$bin"
    readelf -l "$OUT/$bin" | grep -E 'INTERP|LOAD' || true
    readelf -l "$OUT/$bin" | awk '/LOAD/{print $2; exit}' | grep -qx '0x0000000000000000' || {
        echo "First PT_LOAD Offset is not 0 in $bin"; exit 1;
    }
    nm -u "$OUT/$bin" > "$TMP/nm.out"
    test ! -s "$TMP/nm.out" || { echo "Undefined symbols in $bin"; cat "$TMP/nm.out"; exit 1; }
done

echo "--- Smoke test resolute-corebox, resolute-rescue & resolute-dpkg-pure ---"
"$OUT/resolute-corebox" | head -n 2
"$OUT/resolute-corebox" uname -a
"$OUT/resolute-rescue" -c "echo hello-rust | wc -c && test 1 -eq 1 && echo pipe-ok" > "$EV/nostd-smoke.log"
"$OUT/resolute-dpkg-pure" --print-architecture >> "$EV/nostd-smoke.log"
"$OUT/resolute-dpkg-pure" --compare-versions 2.10-5 gt 2.10-4 && echo "pure-ver-ok" >> "$EV/nostd-smoke.log"

mkdir -p "$TMP/pure-root/usr/bin" "$TMP/pure-root/var/lib/dpkg/info" "$TMP/pure-deb/DEBIAN" "$TMP/pure-deb/usr/local/bin"
: > "$TMP/pure-root/var/lib/dpkg/status"
cp "$OUT/resolute-dpkg-pure" "$TMP/pure-root/usr/bin/dpkg"
cat > "$TMP/pure-deb/DEBIAN/control" <<'EOF'
Package: hello-pure
Version: 1.0-1
Architecture: amd64
Maintainer: Resolute Test <test@resolute>
Description: pure rust dpkg smoke test
EOF
cat > "$TMP/pure-deb/usr/local/bin/hello-pure" <<'EOF'
#!/bin/sh
echo hi
EOF
chmod 0755 "$TMP/pure-deb/usr/local/bin/hello-pure"
dpkg-deb -Zgzip -b "$TMP/pure-deb" "$TMP/pure-root/test.deb" >/dev/null
chroot "$TMP/pure-root" /usr/bin/dpkg -i /test.deb >> "$EV/nostd-smoke.log"
chroot "$TMP/pure-root" /usr/bin/dpkg -l >> "$EV/nostd-smoke.log"
test -x "$TMP/pure-root/usr/local/bin/hello-pure"
chroot "$TMP/pure-root" /usr/bin/dpkg -P hello-pure >> "$EV/nostd-smoke.log"
test ! -e "$TMP/pure-root/usr/local/bin/hello-pure"
cat "$EV/nostd-smoke.log"

rm -rf "$TMP"
echo "ALL STAGE 3 USERSPACE BUILDS & TESTS PASSED"
