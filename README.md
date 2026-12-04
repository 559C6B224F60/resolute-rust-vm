# Resolute Rust VM v3.0

**全栈 Rust 重写的超轻量 Ubuntu 26.04 LTS (*Resolute Raccoon*) 虚拟机家族。**  
从 16 位 x86 BIOS / UEFI / AArch64 EL1 自有固件、`< 3.5 MiB` Rust 内核（Asterinas 与裸金属微内核），到零 libc PID 1 服务守护、OpenPGP + TLS 1.3 原生包管理器（`apt`/`dpkg`/`gpgv`）与交互式用户态工具链，在 **8–64 MiB 内存** 下开箱即用。

---

## 四套交付镜像矩阵（2 × 2）

| 镜像代号 | 架构与加速 | 内核与用户态 ABI | 推荐 / 最低内存 | 实测冷启至关机（Apple Silicon HVF） | 适用场景 |
| :--- | :--- | :--- | ---: | ---: | :--- |
| **`ubuntu-arm64`** | ARM64 · Apple Silicon **HVF** / TCG | Asterinas Rust (`2.98 MiB`) + 保留 `glibc`/PAM/Perl ABI | **64 MiB** / 32 MiB | **0.344 s**（5 次中位数） | Apple Silicon 日常主力 Ubuntu、原生 `.deb` 生态 |
| **`pure-arm64`** | ARM64 · Apple Silicon **HVF** / TCG | 自有 Rust EL1→EL0 微内核 (`72.7 KiB`) · **0 libc / 0 `.so`** | **8 MiB** / 8 MiB | **0.172 s**（5 次中位数） | 极速沙箱、零 C 极简终端、TLS 1.3 微设备 |
| **`ubuntu-x86_64`** | x86-64 · KVM / TCG | Asterinas Rust (`3.40 MiB`) + 保留 `glibc`/PAM/Perl ABI | **32 MiB** / 24 MiB | —（Linux/Mac TCG 亚秒级） | x86-64 Ubuntu 26.04 兼容工作站、`512M/4核` 并发负载 |
| **`pure-x86_64`** | x86-64 · KVM / TCG | Asterinas Rust (`3.40 MiB`) · **0 libc / 0 `.so`** | **16 MiB** / 12 MiB | —（12 MiB 离线 BIOS 启动） | 12 MiB 极低内存沙箱、零 libc TLS 1.3 实验 |

> **Apple Silicon 真机 & 公网实测摘要（v3.0.0）**：在 macOS Apple Silicon 上强制 `VM_ACCEL=hvf` 实测，ARM64 极简版 8 MiB 冷启-执行-关机中位数 **`0.172 s`**，ARM64 Ubuntu 版 64 MiB 中位数 **`0.344 s`**；四套镜像均已验证离线 RTC（2026+ UTC）与真实公网 **TLS 1.3** 直连（`ports.ubuntu.com`、`archive.ubuntu.com`、`example.org`、`cloudflare.com`）。详细日志见 [tests/evidence/v3.0-macos-hvf-and-public-tls.log](tests/evidence/v3.0-macos-hvf-and-public-tls.log)。

---

## 30 秒快速上手

### 前置依赖
- **macOS**：`brew install qemu`（Python 3 系统自带）
- **Linux (Debian/Ubuntu)**：`sudo apt install qemu-system-x86 qemu-system-arm qemu-utils python3`

### 方式一：克隆源码后一键启动（自动下载并校验 Release 镜像）

```sh
git clone https://github.com/559C6B224F60/resolute-rust-vm.git
cd resolute-rust-vm

# Apple Silicon Mac 默认启动 ubuntu-arm64；x86-64 主机默认启动 ubuntu-x86_64
./resolute

# 或显式指定任意版本，首次运行会自动从 v3.0.0 Release 下载并校验 SHA-256
./resolute pure-arm64
./resolute ubuntu-x86_64
./resolute pure-x86_64
```

### 方式二：直接下载预打包发行版

前往 **[Releases → v3.0.0](https://github.com/559C6B224F60/resolute-rust-vm/releases/tag/v3.0.0)** 下载对应架构包，校验并启动：

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
unzip Resolute-Rust-VM-v3.0.0-arm64.zip -d resolute-arm64 && cd resolute-arm64
./resolute ubuntu-arm64
```

---

## 日常生产级特性速览

```sh
# 1. 一键沙箱命令执行（透传来宾真实退出码，VM_SNAPSHOT=1 不污染磁盘）
VM_SNAPSHOT=1 ./resolute pure-arm64 --run 'uname -a && date && fetch https://example.org/ /tmp/p.html'

# 2. 宿主机 ↔ 来宾零配置目录桥（单次随机 Token 认证，退出自动清理）
VM_SHARE="$PWD" ./resolute ubuntu-arm64
# 来宾内执行：vm-share ls | vm-share pull src /workspace | vm-share push /workspace/out out

# 3. 安装官方签名 Ubuntu 26.04 软件包
./resolute ubuntu-arm64
# 来宾内执行：apt update && apt install -y jq tree hello

# 4. 持久化 /data 数据盘 + 后台守护进程 + 端口映射 + 性能档位
qemu-img create -f raw data.raw 256M
VM_PROFILE=heavy VM_PORT=8080:8080 VM_DATA_DISK="$PWD/data.raw" VM_INIT_DATA_DISK=1 ./resolute ubuntu-x86_64
# 来宾内执行：vm-doctor | vm-top | vm-service start demo | tty-resize
```

---

## 全栈 Rust 架构

```mermaid
flowchart TB
    Host["宿主机层：./resolute CLI · VM_SHARE Token 文件桥 · QEMU HVF / KVM / TCG"]
    FW["固件与引导：16/32/64-bit Rust BIOS · UEFI BOOTX64.EFI · ARM64 EL1→EL0 ROM"]
    Kernel["Rust 内核层：Asterinas x86_64 & AArch64 (< 3.5 MiB) · 自适应堆/块池 · PL031/CMOS RTC · FEAT_PAN"]
    Core["Rust 系统核心：vm-init (PID 1 + /data + vm-service) · yash3 / VT100 行编辑 + vi · resolute-sysbox"]
    Pkg["Rust 包管理与密码学：resolute-apt · resolute-dpkg · resolute-gpgv (OpenPGP) · resolute-https-pure (TLS 1.3)"]
    ABI["双路线交付：Ubuntu 兼容盘 (保留官方 glibc .deb ABI) ｜ 零 libc 纯 Rust 盘 (0 PT_INTERP / 0 .so)"]

    Host --> FW --> Kernel --> Core --> Pkg --> ABI
```

- **内核与固件深度定制**：消除 x86 启动头汇编并改为 Rust `#[link_section]`；修复 Apple Silicon `FEAT_PAN`（`SCTLR_EL1.SPAN`）、非写回单寄存器 MMIO（消除 `ESR_EL2.ISV=0`）与 `ic ialluis` 缓存同步；实现按物理内存自适应的内核堆与流式页面回收，彻底解决 `512 MiB / 1024 MiB` 4 核并发写入 + 装包 OOM。
- **零 libc 密码学与包管理**：`resolute-nostd-core` 提供 `MmapAllocator`、SHA-256/512、OpenPGP v4 RSA 验签、DEFLATE/GZIP、ERE/BRE 正则；`resolute-https-pure` 基于纯 Rust TLS 1.3 完成端到端 HTTPS 传输与证书校验。
- **生产级终端体验**：兼容盘提供统一 `apt`、`vm-doctor`、`vm-top`、`vm-service`、`tty-resize` 与 `yash3` 持久化历史；极简盘在 8–16 MiB 下提供支持方向键/历史/Tab 补全的 VT100 Shell、零 libc 全屏 `vi` 与 `fetch`。

---

## 核心实测门禁

- **兼容性与包管理**：x86-64 Ubuntu 兼容盘通过 **`acceptance.py` 14/14**、**3,390 组** `dpkg` 版本比较、**8 组** `debconf` 会话；双架构 Ubuntu 盘均通过 **32 MiB** 官方签名 `jq`/`tree`/`hello` 安装及 **64 MiB** DNS + TLS 1.3 实测。
- **高配并发压测**：x86-64（`4 vCPU`）与 ARM64 均通过 **`512 MiB` 与 `1024 MiB`** 下的 4 路并发 32 MiB `dd` 写盘 + 官方签名装包 + 重启哈希校验 + `e2fsck -fn` 零错误。
- **零 libc 审计**：两套纯 Rust 极简盘未剥离 ELF 审计均为 **0 `PT_INTERP`、0 未定义符号、0 `libc`/`musl`**；ARM64 极简盘在 **8 MiB** 即可完成 TLS 1.3 签名装包与重启持久化。

详细数据见 [docs/benchmarks.md](docs/benchmarks.md) 与 [tests/evidence/](tests/evidence/)。

---

## 诚实工程边界

1. **Ubuntu 兼容盘保留的 C/动态库**：为保证未修改的官方 Ubuntu 26.04 `.deb`（如动态链接程序、`PAM` 登录模块及维护脚本）直接运行，`ubuntu-x86_64` 与 `ubuntu-arm64` 保留了 `libc6`、`libpam-modules`、`perl-base`、`openssl` 等最小 ABI 层（可行执行 ELF 去重 Rust 字节占比分别为 `63.42%` 与 `54.35%`）。需要 100% 纯 Rust 请使用 `pure-arm64` 或 `pure-x86_64`。
2. **极简微架构汇编桩**：Asterinas 0.19.0 仍保留最小架构陷入/异常恢复汇编（如 `*_fallible.S`、`bsp_boot.S`），ARM64 微内核保留最小 `svc`/`eret`/CSR/MMIO 内联 `asm!`。
3. **ARM64 SMP 现状**：上游 Asterinas 0.19.0 AArch64 的 `bringup_all_aps()` 与 GICv3 次核初始化尚未实现，因此 `ubuntu-arm64` 与 `pure-arm64` 当前以 **1 vCPU** 运行；传入更高 `VM_SMP` 时启动器会友好提示并自动以 1 vCPU 启动。

---

## 仓库结构与文档导航

```text
.
├── resolute               # 统一入口 CLI（自动拉取校验镜像并按架构启动）
├── README.md              # 项目总览与快速上手
├── LICENSE-NOTICE.md      # 许可与上游组件声明
├── SHA256SUMS             # v3.0.0 发行包与四套镜像权威校验清单
├── docs/                  # 架构剖析、双架构使用指南、基准与构建说明
├── scripts/               # 各架构启动器与构建底包恢复脚本
├── os/                    # 全栈 Rust 核心源码（01–15 号演进与构建模块）
└── tests/                 # 自动化回归套件（suites/）与实测验收证据（evidence/）
```

| 文档 | 内容 |
| :--- | :--- |
| [docs/guide-arm64.md](docs/guide-arm64.md) | ARM64（Apple Silicon HVF）完整使用指南 |
| [docs/guide-x86_64.md](docs/guide-x86_64.md) | x86-64 完整使用指南与高配调优 |
| [docs/architecture.md](docs/architecture.md) | 固件、内核补丁、包管理与宿主桥接架构剖析 |
| [docs/benchmarks.md](docs/benchmarks.md) | 四套镜像实测数据、语言审计与真机 HVF 日志汇总 |
| [docs/building.md](docs/building.md) | 使用 Docker (`nightly-2026-07-21`) 从源码完整重建 |
| [os/README.md](os/README.md) | `os/01`–`os/15` 全模块目录索引 |
