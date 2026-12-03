# Resolute Rust VM v1.0 — 全 Rust 核心系统重写交付与启动指南

本目录面向“极轻量化 Ubuntu 26.04 LTS（Resolute Raccoon）+ 深度全 Rust 重写”目标，完成了 **v1.0 核心系统重写交付**：在保留 Ubuntu 26.04 完整包生态兼容的同时，大幅削减内核启动汇编、C/C++ 用户态二进制与冗余动态库，并将纯 Rust 零 libc 微镜像升级为具备 **OpenPGP RSA-SHA512 验签 + HTTP/1.1 APT 联网装包 + 40+ POSIX 工具箱** 的完整系统。

---

## 一、v1.0 核心重写成果与语言占比量化对比

基于 `14-Rust核心系统重写/audit_language_share.py` 对各镜像根文件系统的 **SHA-256 去重** 逐文件审计（证据见 `Resolute-Rust-VM-Handoff/14-Rust核心系统重写/evidence/language-share-v09-vs-v10.txt`）：

| 镜像版本 | Rust ELF（去重/路径） | 非 Rust 可执行（去重） | 非 Rust `.so`（去重） | 脚本 / 其他数据 | 可执行 ELF Rust 占比（不含 `.so`） | 全部 ELF Rust 占比（含 `.so`） |
| --- | --- | --- | --- | --- | --- | --- |
| `resolute-v09-x86_64`（基线） | 14 唯一 / 128 路径 (`19.17 MiB`) | 296 (`22.40 MiB`) | 381 (`37.26 MiB`) | 253 / 3,167 | 46.12% | 24.32% |
| **`resolute-v10-x86_64`（Ubuntu 26.04 兼容）** | **16 唯一 / 130 路径 (`19.25 MiB`)** | **145 (`13.98 MiB`)** | **128 (`29.52 MiB`)** | 249 / 3,167 | **57.93%** | **30.68%** |
| **`resolute-pure-rust-x86_64`（v1.0 零 libc）** | **7 唯一 / 11 路径 (`0.21 MiB`)** | **0 (`0.00 MiB`)** | **0 (`0.00 MiB`)** | 0 / 7 | **100.00%** | **100.00%** |
| **`resolute-v10-arm64`（ARM64 EL1->EL0）** | **4 唯一 / 6 路径 (`0.14 MiB`)** | **0 (`0.00 MiB`)** | **0 (`0.00 MiB`)** | 0 / 5 | **100.00%** | **100.00%** |

核心代码重写清单：
1. **内核启动头去汇编化**（`11-深层内核与超轻量x86/patches/rust-boot-headers.patch`）：将 Asterinas 0.19.0 的 `multiboot/header.S`、`multiboot2/header.S` 与 `pvh/note.S`（3 个 `.S` 文件）全部重写为纯 Rust `#[link_section]` 静态结构体，`readelf -S resolute-boot` 验证 `.multiboot_header` / `.multiboot2_header` 段完整存在。
2. **`resolute-nostd-core`（零依赖 `#![no_std]` 核心库）**：自研 `MmapVec` 匿名 mmap 内存分配器、`Sha256`/`Sha512`/`Md5`/`crc32`、OpenPGP v4 (RFC 9580) 3072-bit RSA-SHA256/512 验签器（`BigUint` `[u64; 68]` 模幂，支持明文签名 `InRelease` 与 APT 分离签名）、ERE/BRE/固定串正则引擎与 DEFLATE/GZIP 编解码器。
3. **纯 Rust 加密验签与联网包管理**：
   - `resolute-gpgv`（`20,848 B` `#![no_std]` 零 libc）：替代 C 版 GNU `gpgv`，输出标准 `[GNUPG:] GOODSIG`/`VALIDSIG`/`BADSIG` 状态流。
   - `resolute-apt`（`37,232 B` `#![no_std]` 零 libc）：原生 HTTP/1.1 + `gpgv` 验签 + `Packages.gz` 解压与 SHA-256 校验，提供 `apt-get`、`apt-cache`、`apt`、`apt-helper`。
   - `resolute-tar`（`661 KiB` 静态 musl Rust）：原生支持 `.tar.gz`/`.tar.xz`/`.tar.zst`，替代 GNU `tar`。
   - `resolute-dpkg`（默认开启纯 Rust 写事务）：修复 `--local` 转移标记 `":"` 解析，原生解包/配置/校验/卸载。
4. **纯 Rust 系统工具箱与控制流 Shell**：
   - `resolute-sysbox`（`78,192 B` x86-64 / `76,808 B` AArch64 `#![no_std]` 零 libc）：提供 `grep`/`egrep`/`fgrep`、`sed`、`diff`/`cmp`、`find`/`xargs`、`tar`/`gzip`/`gunzip`/`zcat`、`sha256sum`/`sha512sum`/`md5sum`、`dpkg-divert`、`setpriv`、`mount`/`umount`、`hostname`、`which`、`run-parts`、`ischroot`、`tempfile`、`clear`、`nologin`、`nproc`、`free`、`uptime`、`pgrep`/`pkill`、`vmstat`。
   - `resolute-rescue`（`33,136 B` x86-64 / `30,112 B` AArch64 `#![no_std]` 零 libc）：新增运行期动态 `$VAR`/`$?`/`$(...)` 展开、`2>&1`/`2>`/`2>>` 重定向与 `if/then/else/fi`、`for/in/do/done`、`while/do/done` 控制流。
5. **v1.0 Ubuntu Base 冗余 C 二进制与库裁剪**：`resolute-v10-x86_64` 移除 105 个冗余 `gnu*` C 二进制（符号链接重指向 `resolute-corebox` 或 Ubuntu Rust `uutils`）、253 个未使用 `gconv/*.so` 及 24 个非必要 C 工具，非 Rust 可执行数从 296 降至 **145（-51.0%）**，非 Rust `.so` 从 381 降至 **128（-66.4%）**。

---

## 二、macOS 一键启动（3 套交付版本）

在当前目录（`/Users/mac/Documents/Antigravity/Rust VM`）下直接运行：

### 1. x86-64 Ubuntu 26.04 LTS 兼容版（默认指向 `resolute-v10-x86_64`）
```sh
# 默认 32 MiB（rust-bios 极速启动，带完整 Ubuntu 26.04 apt/dpkg 兼容）
./start-macos-x86-ubuntu.sh

# 开启 QEMU NAT 网络并使用纯 Rust APT 更新安装
VM_RAM=96 VM_NET=nat ./start-macos-x86-ubuntu.sh

# 只读快照模式（不改动原始 qcow2）
VM_SNAPSHOT=1 ./start-macos-x86-ubuntu.sh
```

### 2. x86-64 100% 纯 Rust 零 libc 微镜像（`resolute-pure-rust-x86_64`）
```sh
# 默认 16 MiB 极轻启动（镜像仅 3.08 MiB，0 glibc / 0 musl / 0 动态加载器）
./start-macos-x86-pure-rust.sh

# 32 MiB + NAT 联网测试 apt-get / sysbox / dpkg
VM_RAM=32 VM_NET=nat ./start-macos-x86-pure-rust.sh
```

### 3. ARM64 EL1->EL0 原生纯 Rust 系统（默认指向 `resolute-v10-arm64`）
```sh
# Apple Silicon 原生 HVF 硬件加速（8 MiB 内存，约 0.06s 冷启动）
VM_ACCEL=hvf VM_CPU=host VM_RAM=8 ./start-macos-arm64.sh

# 跨平台 TCG 软件仿真
VM_ACCEL=tcg VM_CPU=cortex-a53 VM_RAM=8 ./start-macos-arm64.sh
```

---

## 三、v1.0 实测验证结果与冷启动基准

1. **`resolute-v10-x86_64`**：
   - `checks/acceptance.py all` **14/14 全通**（含 `signed_apt`、`rust_uefi`、`package_runtime`、`remove_reinstall`、`minimal`、`supervision`、`kernel_abi`、`recovery`、`interruption`、`storage`、`low_install`、`fast`、`boundaries`、`reinstall`）。
   - `uefi-integrity.py`、`stack-allocation/test.sh`、`pkg-parity.py`（3,390 项版本比较 + 8 项 debconf 会话）全部通过。
   - `verify_rust_board.py`：**48 MiB (`3.42s`/`3.41s`)、32 MiB (`3.47s`/`3.37s`)、24 MiB (`2.50s`/`2.52s`)** 全部通过并经 `e2fsck -fn` 校验。
   - QEMU NAT 验证 `/usr/local/bin/resolute-apt-get update`（`GOODSIG`）、`install -y hello`、`hello` 与 `apt-cache policy` 通过（`v10-resolute-apt-nat.log`）。
2. **`resolute-pure-rust-x86_64`**：
   - 12 个 ELF 载荷（含包内 `/usr/bin/hello`）未剥离符号表审计：0 `PT_INTERP`、0 未定义符号、0 libc/musl。
   - `verify_pure_rust_vm.py`：**24 MiB (`2.64s`/`2.59s`)、16 MiB (`2.59s`/`2.54s`)** 通过 `dpkg -i/-P`、持久化与 `e2fsck -fn`。
   - `verify_pure_rust_apt.py`：**32 MiB** QEMU NAT 验证 `apt-helper download-file`、篡改 `InRelease` 拒绝（`BADSIG`）、损坏索引拒绝（`Hash Sum mismatch`）、合法源 `apt-get update` + `apt-get install -y hello-resolute`、`sed`/`grep`/`sha256sum` 管道、重启持久化及离线 `e2fsck -fn` 全部通过（`v10-pure-rust-apt.log`）。
3. **`resolute-v10-arm64`**：
   - 7 个 AArch64 ELF 载荷未剥离符号表审计：0 `PT_INTERP`、0 未定义符号、0 libc/musl；内核 EL0 栈扩展至 128 KiB（`USER_STACK_PAGES = 32`）以支持多级 shell 管道与 `sed`/`grep` 正则。
   - Docker QEMU TCG **8 MiB (`0.25s`/`0.22s`)、16 MiB (`0.24s`/`0.39s`)** 及 macOS **Apple Silicon HVF 8 MiB (`0.06s`/`0.05s`)** 均通过 `dpkg -i`、`for` 循环、`sed`/`grep`、`sha256sum`、重启持久化与 `e2fsck -fn`。
4. **macOS 原生 QEMU 5 次冷启动基准（`11-深层内核与超轻量x86/evidence/macos-benchmarks.log`）**：
   - `x86_64 Ubuntu 26.04 (rust-bios, 32 MiB, tcg)`：中位启动 **0.82s**，宿主机中位 RSS **100.1 MiB**
   - `x86_64 Pure-Rust Zero-Libc (rust-bios, 16 MiB, tcg)`：中位启动 **0.61s**，宿主机中位 RSS **72.2 MiB**
   - `ARM64 EL0 Pure-Rust (virt-10.0, 8 MiB, tcg)`：中位启动 **0.06s**，宿主机中位 RSS **40.5 MiB**
   - `ARM64 EL0 Pure-Rust (virt-10.0, 8 MiB, Apple HVF host)`：中位启动 **0.06s**，宿主机中位 RSS **37.7 MiB**

---

## 四、交付清单与 SHA-256 校验值

| 文件路径（相对 `Resolute-Rust-VM-Handoff/`） | 字节数 | SHA-256 |
| --- | ---: | --- |
| `resolute-v10-x86_64/resolute-rust.qcow2` | `37,421,056` | `ca49cf94c193db028e1185582710417738851c33f3b9fb3c10ca556b9f6ea668` |
| `resolute-v10-x86_64/resolute-kernel` | `5,658,904` | `e46e91953935b7b5fb0ee3bed792f934975a626b179a3a92e7664282814a9e45` |
| `resolute-v10-x86_64/BOOTX64.EFI` | `6,144` | `aca41d35e626f9d8cce82f1c8edb46d8739b2d7072cd8748484f9d7169112438` |
| `resolute-v10-x86_64/bios.bin` | `65,536` | `d98590469acebf5ce5adce7f539b9d6f2e6c7ccd14bba97d49a6364f77f00b18` |
| `resolute-v10-x86_64/vdso_x86_64.so` | `2,456` | `087d67f4b0a8041e5e7a4ad07539bc9f9b02ac50c5b05446a2ab426999cd3eea` |
| `resolute-pure-rust-x86_64/resolute-pure-rust.qcow2` | `3,230,720` | `60153c7a4426db45bb3487817f9746af2eeaf8b8d96b467d0cd05fc0e138e933` |
| `resolute-pure-rust-x86_64/resolute-kernel` | `5,658,904` | `516225cb08f9e1b8dda33d73a81f16f4b4f9231d5cb8fdc3ca9ac8ff0bae56d7` |
| `resolute-pure-rust-x86_64/BOOTX64.EFI` | `6,144` | `aca41d35e626f9d8cce82f1c8edb46d8739b2d7072cd8748484f9d7169112438` |
| `resolute-pure-rust-x86_64/bios.bin` | `65,536` | `d98590469acebf5ce5adce7f539b9d6f2e6c7ccd14bba97d49a6364f77f00b18` |
| `resolute-v10-arm64/resolute-arm64-v02.rom` | `40,883` | `460b02faf83f0062e910e6e7b07a3d18f80b7e0657541271a0eb11eb9bd4d85b` |
| `resolute-v10-arm64/rootfs.ext2` | `16,777,216` | `c8768de016bb4f62d872c9883155eaf6eef22a0b093286c2a27e743bfde63bcc` |

---

## 五、诚实工程边界说明

1. `resolute-v10-x86_64` 为保持与第三方 Ubuntu 26.04 动态链接 `.deb`（如原版 `apt`、`dpkg-deb`、`dash`/`bash`）的 ABI 兼容，根盘保留了必要的 glibc 与基础动态库（128 个 `.so` / 145 个非 Rust 可执行文件）。若追求彻底零 C/零 libc，请使用 `resolute-pure-rust-x86_64` 或 `resolute-v10-arm64`。
2. 内核态已消除 x86 引导头 `.S` 文件与 `vdso` `global_asm!`，但 Asterinas 0.19.0 `ostd/src/arch/x86/` 仍保留上下文切换、IDT/SYSCALL/trap 桩及 `*_fallible.S` 缺页恢复表；ARM64 微内核 `hal.rs`/`reset.rs`/`trap.rs` 保留最小 `svc`/`eret`/CSR 内联 `asm!`。
3. ARM64 (`resolute-v10-arm64`) 当前聚焦静态 `#![no_std]` AArch64 EL0 用户态与本地/管道/包事务，尚未接入 VirtIO-net 网卡驱动与动态加载器 `ld-linux-aarch64.so.1`。
