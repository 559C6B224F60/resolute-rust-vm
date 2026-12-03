# Resolute Rust VM v1.0 · 全 Rust 核心系统重写

面向低配电脑的极轻量 Linux 虚拟机。在保留 Ubuntu 26.04 LTS（Resolute Raccoon）完整包生态兼容的同时，大幅削减内核启动汇编与 C/C++ 用户态二进制，并把纯 Rust 零 libc 微镜像升级为具备 **OpenPGP RSA-SHA512 验签 + HTTP/1.1 APT 联网装包 + 40+ POSIX 工具箱** 的完整系统。

三个镜像全部可在 macOS / Linux 上用 QEMU 直接启动，无需 GRUB：

| 镜像 | 目标 | 默认内存 | 冷启动（宿主实测） |
| --- | --- | ---: | ---: |
| `resolute-v10-x86_64` | Ubuntu 26.04 兼容，保留 glibc ABI | 32 MiB | 0.82 s |
| `resolute-pure-rust-x86_64` | 100% 纯 Rust，零 libc / 零 musl / 零动态加载器 | 16 MiB | 0.61 s |
| `resolute-v10-arm64` | 原生 ARM64 EL1→EL0 纯 Rust 微内核 | 8 MiB | 0.06 s（Apple HVF） |

> 非官方实验构建。整套 Ubuntu 的 Rust 重写尚未完成，边界见[诚实工程边界](#诚实工程边界)。

---

## 下载

发行包见 **[Releases → v1.0.0](https://github.com/559C6B224F60/resolute-rust-vm/releases/tag/v1.0.0)**（无需登录）。

| 资产 | 大小 | SHA-256 |
| --- | ---: | --- |
| `Resolute-Rust-VM-v1.0-HandoffV1.00.zip` | 115,689,795 字节（110.3 MiB） | `7bec42e9d39f56ffb0a8f33988304e5d02fd2109fa717df3d8c4f229e4ac6fd4` |

外层包内还带一个同内容的内层包 `Resolute-Rust-VM-v1.0-Handoff.zip`（`410fe76b3f243de082c2a97efe8a29a03e3dcb088741cdecf81c2d14ebd0b771`）与三个启动脚本。

### 解压与启动（macOS）

```sh
unzip Resolute-Rust-VM-v1.0-HandoffV1.00.zip -d resolute-v1.0
cd resolute-v1.0
unzip Resolute-Rust-VM-v1.0-Handoff.zip        # 生成 Resolute-Rust-VM-Handoff/
brew install qemu

./start-macos-x86-ubuntu.sh                    # Ubuntu 26.04 兼容镜像，32 MiB
./start-macos-x86-pure-rust.sh                 # 纯 Rust 零 libc 微镜像，16 MiB
VM_ACCEL=hvf VM_CPU=host ./start-macos-arm64.sh  # Apple Silicon 原生 HVF，8 MiB
```

### 解压与启动（Linux x86-64）

```sh
sudo apt install qemu-system-x86 qemu-system-arm
cd Resolute-Rust-VM-Handoff
shasum -a 256 -c SHA256SUMS-v1.0

sh reverify_all_v09.sh                          # v0.9 全量复核（可选）
```

Linux 下可直接用包内各目录自带的 `start.sh` / `verify_*.py`；启动脚本默认按 `/opt/homebrew/bin` 查找 QEMU，找不到会回退到 `PATH`，可用 `QEMU_SYSTEM_X86_64=` 覆盖。

常用环境变量：`VM_RAM`（内存）、`VM_NET=nat`（开启 NAT 联网）、`VM_BOOT=rust-bios|uefi|direct`（引导路径）、`VM_ACCEL=tcg|hvf`、`VM_SNAPSHOT=1`（只读快照启动，不改盘）。

---

## 语言占比（逐文件 SHA-256 去重审计）

由 `14-Rust核心系统重写/audit_language_share.py` 对各镜像根文件系统实测：

| 镜像 | Rust ELF（去重/路径） | 非 Rust 可执行 | 非 Rust `.so` | 可执行 ELF Rust 占比 | 全部 ELF Rust 占比 |
| --- | --- | --- | --- | ---: | ---: |
| `resolute-v09-x86_64`（基线） | 14 / 128 路径（19.17 MiB） | 296（22.40 MiB） | 381（37.26 MiB） | 46.12% | 24.32% |
| **`resolute-v10-x86_64`** | **16 / 130 路径（19.25 MiB）** | **145（13.98 MiB）** | **128（29.52 MiB）** | **57.93%** | **30.68%** |
| **`resolute-pure-rust-x86_64`** | **7 / 11 路径（0.21 MiB）** | **0** | **0** | **100%** | **100%** |
| **`resolute-v10-arm64`** | **4 / 6 路径（0.14 MiB）** | **0** | **0** | **100%** | **100%** |

---

## v1.0 重写清单

1. **内核启动头去汇编化** —— Asterinas 0.19.0 的 `multiboot/header.S`、`multiboot2/header.S`、`pvh/note.S` 三个 `.S` 文件全部改写为纯 Rust `#[link_section]` 静态结构体，`readelf -S` 验证 `.multiboot_header` / `.multiboot2_header` 段完整存在。
2. **`resolute-nostd-core`** —— 零依赖 `#![no_std]` 核心库：匿名 mmap 分配器 `MmapVec`、SHA-256/SHA-512/MD5/CRC32、OpenPGP v4（RFC 9580）3072-bit RSA 验签器、ERE/BRE 正则引擎、DEFLATE/GZIP 编解码器。
3. **纯 Rust 加密验签与联网包管理** —— `resolute-gpgv`（20,848 B，零 libc，输出标准 `[GNUPG:]` 状态流）、`resolute-apt`（37,232 B，原生 HTTP/1.1 + 验签 + `Packages.gz` 校验）、`resolute-tar`、`resolute-dpkg`（纯 Rust 写事务）。
4. **纯 Rust 系统工具箱与控制流 Shell** —— `resolute-sysbox`（78,192 B x86-64 / 76,808 B AArch64，零 libc）提供 `grep`/`sed`/`diff`/`find`/`tar`/`gzip`/`sha256sum` 等 40+ 命令。

---

## 实测

- `resolute-v10-x86_64`：`checks/acceptance.py all` **14/14 全通**；`pkg-parity.py` 覆盖 3,390 组版本比较与 8 组 debconf 会话；QEMU NAT 下 `apt-get update`（`GOODSIG`）与 `install -y hello` 通过。
- `resolute-pure-rust-x86_64`：12 个 ELF 载荷审计 **0 `PT_INTERP`、0 未定义符号、0 libc/musl**；24/16 MiB 通过 `dpkg -i`/`-P`、重启持久化与 `e2fsck -fn`；32 MiB NAT 下验证篡改 `InRelease` 被拒（`BADSIG`）。
- `resolute-v10-arm64`：7 个 AArch64 ELF 载荷 0 libc/musl；8 MiB（Docker TCG 0.25 s / macOS HVF 0.06 s）通过 `dpkg -i`、管道、`sed`/`grep`、重启持久化。
- macOS 原生 QEMU 各 5 次冷启动中位数：x86_64 Ubuntu 32 MiB **0.82 s**（宿主 RSS 100.1 MiB）、纯 Rust 16 MiB **0.61 s**（72.2 MiB）、ARM64 8 MiB TCG **0.06 s**（40.5 MiB）、ARM64 8 MiB HVF **0.06 s**（37.7 MiB）。

---

## 包内结构

```
Resolute-Rust-VM-Handoff/
├── README-先读我.md                  交接导航
├── SHA256SUMS / SHA256SUMS-v1.0      校验清单
├── 00-交接/                          交接手册、工单、结项差距
├── 01~08-…/                          复位试验、冷启动串口、实模式栈、32 位保护模式、验收输入、独立构建、64 位长模式、dpkg 查询
├── 09-内核交接/                      自有固件 → v0.7 内核交接记录
├── 10-ARM64/                         ARM64 原型
├── 11-深层内核与超轻量x86/            内核补丁与 macOS 基准日志
├── 12-Rust包管理与用户态/
├── 13-ARM64内核与EL0用户态/
├── 14-Rust核心系统重写/               v1.0 源码、补丁、审计脚本与证据
├── resolute-v09-x86_64/               v0.9 基线镜像
├── resolute-v09-arm64/
├── resolute-v10-x86_64/               v1.0 Ubuntu 兼容镜像
├── resolute-pure-rust-x86_64/         v1.0 纯 Rust 零 libc 镜像
├── resolute-v10-arm64/                v1.0 ARM64 EL1→EL0 镜像
└── Resolute-Rust-VM-0.7.zip           v0.7 原版完整项目（可启动 qcow2）
```

---

## 校验

```sh
shasum -a 256 Resolute-Rust-VM-v1.0-HandoffV1.00.zip      # 比对 7bec42e9…
cd Resolute-Rust-VM-Handoff && shasum -a 256 -c SHA256SUMS-v1.0
```

---

## 诚实工程边界

1. `resolute-v10-x86_64` 为保持与第三方 Ubuntu 26.04 动态链接 `.deb`（原版 `apt`、`dpkg-deb`、`dash`/`bash`）的 ABI 兼容，根盘保留必要 glibc 与基础动态库（128 个 `.so`、145 个非 Rust 可执行文件）。追求零 C 请用 `resolute-pure-rust-x86_64` 或 `resolute-v10-arm64`。
2. 内核态已消除 x86 引导头 `.S` 与 vDSO `global_asm!`，但 Asterinas 0.19.0 `ostd/src/arch/x86/` 仍保留上下文切换、IDT/SYSCALL/trap 桩及 `*_fallible.S` 缺页恢复表；ARM64 微内核 `hal.rs`/`reset.rs`/`trap.rs` 保留最小 `svc`/`eret`/CSR 内联 `asm!`。
3. ARM64 当前聚焦静态 `#![no_std]` AArch64 EL0 用户态与本地/管道/包事务，尚未接入 VirtIO-net 与动态加载器 `ld-linux-aarch64.so.1`。
4. 未验证桌面环境、任意 Ubuntu 软件包、VirtualBox、VMware 或生产用途。来宾 `uname -r` 显示 Linux ABI 版本，`vm-status` 显示实际内核。
5. 开发与验收主要在 x86-64 Linux 宿主完成；macOS 侧为 Homebrew QEMU 上的补充验证。

---

## 文档

| 文档 | 内容 |
| --- | --- |
| [docs/README-v1.0-全Rust重写交付与启动指南.md](docs/README-v1.0-全Rust重写交付与启动指南.md) | v1.0 完整交付说明、逐项 SHA-256 清单 |
| [docs/README-交接导航.md](docs/README-交接导航.md) | 交接包阅读顺序与历史存档索引 |
| [docs/全Rust重写交接手册.md](docs/全Rust重写交接手册.md) | 交接手册与下一轮实施工单 |
| [docs/v1.0-继续开发交接提示词与需求规范.md](docs/v1.0-继续开发交接提示词与需求规范.md) | v1.0 → v2.0 接手提示词与需求规范 |
| [docs/结项差距.md](docs/结项差距.md) | 完成度与验收缺口 |
| [docs/README-v0.7.md](docs/README-v0.7.md) | v0.7 历史说明 |

---

## 历史版本

| 版本 | 说明 |
| --- | --- |
| [v0.7.0](https://github.com/559C6B224F60/resolute-rust-vm/releases/tag/v0.7.0) | x86-64 命令行虚拟机（Ubuntu Base 26.04 LTS + Asterinas Rust 内核），96 MiB 默认 |
| **v1.0.0** | 全 Rust 核心系统重写，三个可启动镜像 + 完整交接包 |

本仓库为个人实验项目，未声明开源许可证。转载或复用请先联系作者。
