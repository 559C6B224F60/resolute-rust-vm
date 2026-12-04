FROM --platform=linux/amd64 debian:trixie-slim

ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo \
    PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

RUN set -eux; \
    apt-get update; \
    apt-get install -y --no-install-recommends \
        ca-certificates curl xz-utils patch binutils gcc libc6-dev musl-tools \
        e2fsprogs dpkg mtools python3 python3-pexpect openssl \
        qemu-system-x86 qemu-system-arm qemu-utils unzip file git gpg gpgv zstd make diffutils; \
    apt-get install -y --no-install-recommends llvm-22; \
    ln -sf /usr/lib/llvm-22/bin/llc /usr/local/bin/llc-22; \
    llc-22 --version | grep -q "LLVM version 22.1.8"; \
    rm -rf /var/lib/apt/lists/*

RUN --mount=type=secret,id=trust,target=/run/secrets/build-ca.pem set -eux; \
    if [ -r /run/secrets/build-ca.pem ]; then \
        export SSL_CERT_FILE=/run/secrets/build-ca.pem CURL_CA_BUNDLE=/run/secrets/build-ca.pem; \
    fi; \
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal --default-toolchain nightly-2026-07-21; \
    rustup component add --toolchain nightly-2026-07-21 rust-src; \
    rustup target add --toolchain nightly-2026-07-21 \
        x86_64-unknown-none \
        x86_64-unknown-linux-musl \
        x86_64-unknown-linux-gnu \
        aarch64-unknown-none-softfloat \
        aarch64-unknown-linux-musl; \
    rustc +nightly-2026-07-21 -vV | grep -q "commit-hash: 87e5904f5eb6398af6b22eac2802c78934260c48"

WORKDIR /work
