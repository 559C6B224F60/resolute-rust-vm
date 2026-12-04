# Ubuntu 26.04 兼容系统的全 Rust 重写交接手册

## 循环接续

x86-64 已实测用自有 Rust 固件、ACPI、PCI 和 xAPIC 启动冻结的 Asterinas，进入原 Ubuntu Base 用户态。40 与 48 MiB 通过跨启动持久化。继续验证和修复 32 MiB 进程栈、用户页表分配及错误返回，然后逐段替换现有内核和用户态来源缺口。ARM64 继续以独立 ELF、EL0、AArch64 Linux 系统调用为下一验收项。

## 当前交接状态（v1.0 核心系统全 Rust 重写交付完成）

v1.0 在 v0.9 基础上完成了内核启动头去汇编化、零依赖 `#![no_std]` 加密验签与联网 APT（`resolute-gpgv` / `resolute-apt`）、40+ POSIX 工具箱（`resolute-sysbox`）、控制流 Shell（`resolute-rescue`）、默认纯 Rust `resolute-dpkg` 及 Ubuntu Base 冗余 C 组件裁剪，交付三套可验证镜像：

1. **x86-64 Ubuntu 26.04 LTS 兼容版**（[`resolute-v10-x86_64/`](../resolute-v10-x86_64/) + [`start-macos-x86-ubuntu.sh`](../../start-macos-x86-ubuntu.sh)）：
   - 内核通过 [`rust-boot-headers.patch`](../11-深层内核与超轻量x86/patches/rust-boot-headers.patch) 将 `multiboot/header.S`、`multiboot2/header.S`、`pvh/note.S` 替换为纯 Rust `#[link_section]` 静态表；用户态接入 `resolute-sysbox`、`resolute-gpgv`、`resolute-apt`、`resolute-tar` 与默认纯 Rust 写事务 `resolute-dpkg`，并移除 105 个 `gnu*` C 二进制与 253 个未使用 `gconv/*.so`。
   - 语言占比审计（[`language-share-v09-vs-v10.txt`](../14-Rust核心系统重写/evidence/language-share-v09-vs-v10.txt)）：非 Rust 可执行文件由 296 降至 **145（-51.0%）**，非 Rust `.so` 由 381 降至 **128（-66.4%）**，可执行 ELF Rust 占比升至 **57.93%**，全部 ELF Rust 占比升至 **30.68%**。
   - 复验：`acceptance.py all` **14/14**、`uefi-integrity.py`、`stack-allocation/test.sh`、`pkg-parity.py`（3,390 项版本比较 + 8 项 debconf）全通；`verify_rust_board.py` **48/32/24 MiB** 全通且 `e2fsck -fn` 干净；QEMU NAT 原生 `resolute-apt-get update/install` 通过；macOS 32 MiB TCG 中位冷启动 **0.82s**（RSS **100.1 MiB**）。

2. **x86-64 100% 纯 Rust 零 libc 微镜像**（[`resolute-pure-rust-x86_64/`](../resolute-pure-rust-x86_64/) + [`start-macos-x86-pure-rust.sh`](../../start-macos-x86-pure-rust.sh)）：
   - **100.00% Rust**（7 唯一 ELF / 11 路径，0 glibc / 0 musl / 0 非 Rust `.so` / 0 脚本），镜像 [`resolute-pure-rust.qcow2`](../resolute-pure-rust-x86_64/resolute-pure-rust.qcow2) 为 **`3,230,720` 字节（3.08 MiB）**，集成 `resolute-sysbox`、`resolute-gpgv`、`resolute-apt` 与 `0x200000` 去 `.S` 引导头微内核。
   - 复验：12 项未剥离符号表审计全通；`verify_pure_rust_vm.py` **24/16 MiB** 全通；[`verify_pure_rust_apt.py`](../14-Rust核心系统重写/verify_pure_rust_apt.py) 在 **32 MiB** QEMU NAT 下通过 OpenPGP RSA-SHA512 `GOODSIG`、`BADSIG` 拒绝、`Hash Sum mismatch` 拒绝、`apt-get install hello-resolute`、`sed`/`grep`/`sha256sum`、重启持久化与 `e2fsck -fn`；macOS 16 MiB TCG 中位冷启动 **0.61s**（RSS **72.2 MiB**）。

3. **原生 ARM64 EL1->EL0 纯 Rust 系统**（[`resolute-v10-arm64/`](../resolute-v10-arm64/) + [`start-macos-arm64.sh`](../../start-macos-arm64.sh)）：
   - **100.00% Rust**（4 唯一 ELF / 6 路径，`0.14 MiB`），EL1 微内核 ROM [`resolute-arm64-v02.rom`](../resolute-v10-arm64/resolute-arm64-v02.rom)（`40,883` 字节，EL0 栈扩至 128 KiB）搭配 `resolute-rescue`、`resolute-corebox`、`resolute-sysbox`、`resolute-dpkg-pure`。
   - 复验：Docker TCG **8/16 MiB** 与 macOS **Apple Silicon HVF 8 MiB** 均通过 `dpkg -i`、`for` 循环、`sed`/`grep`、`sha256sum`、重启持久化与 `e2fsck -fn`；macOS 8 MiB 中位冷启动 **0.06s**（TCG RSS **40.5 MiB** / Apple HVF RSS **37.7 MiB**）。

[v1.0 全 Rust 重写交付与启动指南](../../README-v1.0-全Rust重写交付与启动指南.md)

## 当前交接状态（v0.9 交付与 Red-Team 加固后复验完成，历史归档）

v0.9 已交付三套可通过宿主机 macOS 原生 QEMU（11.1.4）冷启动的可验证镜像与顶层一键启动器：

1. **x86-64 Ubuntu 26.04 LTS 兼容版**（[`resolute-v09-x86_64/`](../resolute-v09-x86_64/) + [`start-macos-x86-ubuntu.sh`](../../start-macos-x86-ubuntu.sh)）：
   - 自有 64 KiB `rust-bios`（[`bios.bin`](../resolute-v09-x86_64/bios.bin)，SHA-256 `d98590469acebf5ce5adce7f539b9d6f2e6c7ccd14bba97d49a6364f77f00b18`）直接引导打补丁后的 Asterinas v0.9 内核（[`resolute-kernel`](../resolute-v09-x86_64/resolute-kernel)，`5,654,816` 字节；含非连续内核栈 32 页、`ultra-light-pools` 64 块、消除 `global_asm!` 的 [`vdso_x86_64.so`](../resolute-v09-x86_64/vdso_x86_64.so) 与可失败用户任务创建）。
   - 用户态已接入纯 Rust `resolute-dpkg-query`（21 项精确对照通过）、纯 Rust 写事务 `resolute-dpkg`（Red-Team 加固路径穿越与符号链接越狱隔离，`test_dpkg_tx.py` 通过），以及零 libc `#![no_std]` `vm-init` / `resolute-rescue` / `resolute-corebox`。当可用内存 `< 24 MiB` 时 `vm-init` 自动启用 `resolute-rescue`；`>= 32 MiB` 保留 Ubuntu 26.04 Base 兼容路径与 `yash3`。
   - 复验记录：全量 14 项 `checks/acceptance.py all` + `v09-pkg-parity.log`（3,390 项版本比较 + 8 项 debconf）+ `v09-stack-allocation.log` + `v09-uefi-integrity.log` 全通过；加固后复跑 `package_runtime`/`remove_reinstall`/`minimal` 全通过；`verify_rust_board.py` 实测 **48 MiB（3.19s/3.24s）、32 MiB（3.25s/3.26s）、24 MiB（2.51s/2.49s）** 全通且 `e2fsck -fn` 干净（`20 MiB` 触发实体内存下限）；macOS 原生 QEMU 32 MiB TCG 5 次冷启动中位耗时 **0.77s**，宿主机中位 RSS **99.2 MiB**。

2. **x86-64 100% 纯 Rust 零 libc 微镜像**（[`resolute-pure-rust-x86_64/`](../resolute-pure-rust-x86_64/) + [`start-macos-x86-pure-rust.sh`](../../start-macos-x86-pure-rust.sh)）：
   - 零 `ubuntu-base` / 零 glibc / 零 musl 静态构建，[`resolute-kernel`](../resolute-pure-rust-x86_64/resolute-kernel) 重定位至 `KERNEL_LMA=0x200000`（2 MiB，与 16 MiB guest RAM 留出充足空间），磁盘镜像 [`resolute-pure-rust.qcow2`](../resolute-pure-rust-x86_64/resolute-pure-rust.qcow2) 仅 **`3,144,704` 字节（3.0 MiB）**。
   - [`pure-rust-audit.tsv`](../12-Rust包管理与用户态/evidence/pure-rust-audit.tsv) 对镜像内全部 9 个 ELF 载荷（含包内 `/usr/bin/hello`）做未 strip 符号表核查：0 个 `PT_INTERP`、0 个未定义符号、0 个 libc/musl 符号。
   - 复验记录：`verify_pure_rust_vm.py` 实测 **24 MiB（2.55s/2.42s）与 16 MiB（2.43s/2.47s）** 通过 `dpkg -i/-P`、管道、重启持久化与 `e2fsck -fn`（16 MiB 下 `MemTotal: 10244 kB`、`MemAvailable: 4356 kB`；12 MiB 触及下限）；macOS 16 MiB TCG 5 次冷启动中位 **0.60s**，中位 RSS **71.8 MiB**。

3. **原生 ARM64 EL1->EL0 纯 Rust 系统**（[`resolute-v09-arm64/`](../resolute-v09-arm64/) + [`start-macos-arm64.sh`](../../start-macos-arm64.sh)）：
   - 完全重写的 `#![no_std]` AArch64 EL1 微内核 ROM [`resolute-arm64-v02.rom`](../resolute-v09-arm64/resolute-arm64-v02.rom) 仅 **`40,883` 字节**（SHA-256 `9e7842765c23c6ec7ad9d22a15fd2cc16d127abd1640b9a82262c2a5941affb6`），搭配 16 MiB 可写 [`rootfs.ext2`](../resolute-v09-arm64/rootfs.ext2) 与全静态 `#![no_std]` EL0 用户态（`aarch64-unknown-none-softfloat` 6 个 ELF 零未定义符号/零 libc）。Red-Team 修复了 ext2 位图/缓冲别名、双/三重间接块释放、`fork` PID 复用与 VirtIO-blk 基于 ARM 通用计时器的 5 秒 flush 超时。
   - 复验记录：Docker QEMU TCG **8 MiB（0.22s/0.23s）与 16 MiB（0.20s/0.21s）** 均通过 `dpkg -i/-P`、持久化与 `e2fsck -fn`；macOS 原生 **Apple Silicon HVF（`-accel hvf -cpu host -m 8M`）** 实测端到端包安装/卸载与重启持久化通过；macOS 8 MiB 冷启动中位 **0.05s**（TCG RSS **40.2 MiB** / Apple HVF RSS **37.0 MiB**）。

> 说明：以下为历史交接快照原文，供追溯早期里程碑与严格“零内联汇编”对照边界。

[最新整盘记录](自有固件整盘验收.md) · [v0.9 交付与启动指南](../../README-v0.9-交付与启动指南.md)

## 当前交接状态（早期基线存档）

用户已指定同时推进原生 ARM64。两种架构的完整 Ubuntu 行为与全来宾来源仍分别验收。当前可下载的 ARM64 原型用标准 Rust nightly 构建，1 vCPU、8 MiB 已在真实 QEMU 从复位走到串口。根目录能运行 `pwd`、`ls`、`cd`、`cat`，记录盘支持 `save`、跨进程重启 `load` 和损坏回退。默认闲时使用 WFI。展开 `10-ARM64/Resolute-Rust-ARM64.zip` 阅读其 README，Linux 运行 `sh start.sh`。

x86-64 M05 已通过原规定的固定工具链和 QEMU q35 32 MiB 冷启动；寄存器 RIP=`0xffff4010`、EFER=`0x500`，COM1 输出 `L`，核对了全部 2,560 个页表项。独立的保护模式交接路径也已通过两组 fw_cfg DMA 和真实 v0.7 内核入口，后者在 `0x01001248` 接收 Multiboot 交接。挂 v0.7 盘继续启动的试验进入内核错误栈，登录仍是下一项。交接包内保留了这组成功与失败的原始记录。

详见[本次双架构验收](本次双架构验收.md)。

## 历史手册与验收定义

当前打包的手册快照原文。包内链接可以离线打开。[在线手册](https://chatgpt.com/space/page_7e9d478e10948191bae01dabd54ee691)

最终交付物是一张从虚拟 CPU 复位到关机、来宾中所有可执行代码都可追溯到 Rust 源码的 x86-64 虚拟机镜像。Ubuntu 26.04 定义软件能够观察到的行为。v0.7.0 是能运行和回归测试的迁移起点。首先要解决的架构问题是无 OVMF 和无手写汇编的早期启动能否在所选机器与工具链上成立。

[早期交接资料](早期交接资料.zip)

交接包可离线阅读，包含中文手册、10 张按依赖排序的工单、88 项软件包清单、79 个维护入口及两组虚拟机验收记录。

# 完全 Rust 的验收定义

1. **核查边界是来宾。** 从第一条来宾指令起，逐项覆盖复位固件、选件 ROM、引导器、CPU 模式切换、异常入口、系统调用、上下文切换、内存管理、驱动、文件系统、vDSO、运行库、动态加载器、PID 1、命令、包管理、恢复环境，以及安装、升级和卸载时会执行的代码。固件存在于宿主目录但映射给来宾执行，仍在范围内。宿主 OS、QEMU 本体和只在宿主运行的 rustc/LLVM、打包工具记录为外部工具。若未来交付自举工具链，它有独立的来源清单。

2. **按源码来源判定。** Rust 编译生成的机器码可以交付。编译产物中的 `.S` 输入、`asm!`、`global_asm!`、`naked_asm!`、构建脚本手工写入的操作码、C/C++ 静态库、被嵌入的原生对象和无法解释的固件都记为未完成。带可验证前置条件的 `unsafe Rust`、由 Rust 实现的 C ABI 导出和有来源的编译器内建可以通过。逐项确认目标平台实际链接的 compiler builtins 及运行时实现。数据、证书、字库和声明式配置独立记账，能执行的脚本、字节码和插件追到实际来源。[Rust 的汇编定义](https://doc.rust-lang.org/reference/inline-assembly.html)

3. **同一份官方包有两个用途。** 把官方 `.deb` 放进可丢弃的对照盘，测试 ELF、系统调用、包格式、依赖与维护脚本语义。正式全 Rust 盘使用来自可核验 Rust 源码的重建包和 Rust 维护动作。为每条暂用的原版后端记录调用条件、替代实现和移除用例；最终盘移除这类后端，并在断网条件下验收启动、恢复、安装、升级与关机。

4. **证据要覆盖所有随盘代码。** 每个 EFI、ELF、静态库成员、共享库、脚本、插件和可执行固件记录路径、来源版本、源码摘要、构建配方、链接映射和运行阶段。把静态清单与运行记录交叉核对，包含很少触发的恢复、卸载路径和未被样本加载的对象。最终报告给出非 Rust 项数、来源未知项数和未登记可执行项数，三项都须为零。单看 `.rs` 行数、`Cargo.lock`、`ldd` 或一次开机都不能得出这个结论。

# 无汇编启动的可行性试验

先固定当前项目的 QEMU q35、x86-64、1 vCPU、串口和明确的设备清单。给接手者两项独立试验。第一项要求从复位向量经自有 Rust 固件到首个串口字节，关闭或盘点设备选件 ROM，保存固件链接图、入口反汇编和串口记录。第二项要求进入用户态，执行一次系统调用并返回，再完成一次受控时钟中断和任务切换，核对寄存器、栈和返回地址。引导器若从既有 UEFI 服务起跑，证明范围只从固件交接处开始。[Rust UEFI 目标](https://doc.rust-lang.org/rustc/platform-support/unknown-uefi.html) · [UEFI 规范](https://uefi.org/specs/UEFI/2.11/)

把复位模式、段/页表切换、端口 I/O、中断返回和用户态返回逐项对应到目标 Rust 编译器能表达的操作。现有代码可从 `src/uefi-loader/handoff.S`、`src/init.rs`、`kernel/vdso/vdso.rs` 以及 Asterinas 的 `ostd/src/arch/x86/trap/` 着手。若某一步只有手写指令实现，提交最小编译样例、工具链版本、缺失语义和可选的 Rust 编译器后端工作，状态保持“严格目标受阻”。当前尚无覆盖整个链条的无手写汇编证明。

# 三个构建目录与包来源

给同一源码树保留三个独立的产物目录。第一目录保存已校验的 v0.7 和快照，提供可用的串口工作环境。第二目录用 Canonical 官方内核及官方二进制做行为对照。第三目录从空根目录开始组装严格镜像，只按已审计清单引入文件和固件。每次修改在新的 qcow2 写入层运行；关机后记录父盘 SHA-256。需要验证新版包时从冻结的旧快照升级一次，并从空盘安装一次，比较结果。回退使用上一个已经验收的整盘或快照。

将“自行用 Rust 重写”“经审计复用的上游 Rust”“混合”“原版非 Rust”“纯数据”“来源未知”分开记录。要报告自行重写进度时只统计第一类。构建机脚本可以组织过程，若它们往来宾产物写入手工机器码或搬运原生对象，该产物仍需追源。对可执行文件记录 `sha256 / stage / input source / compiler target / linked objects / interpreter / fallback / evidence`，同一类型的文件使用相同判定。整盘总表还要检查未安装但开机或恢复时从固件、启动参数载入的可执行内容。

# 可启动的迁移基线

从项目 Release 下载完整 ZIP，解压到新目录。Linux x86-64 宿主安装 QEMU 后执行 `sh start-linux.sh`。默认 1 vCPU、96 MiB、UEFI、网络关闭。在 `resolute#` 输入 `vm-status` 查看实际内核，输入 `exit` 同步根盘并关机。32 MiB 的 `VM_RAM=32 sh start-linux.sh` 走直接引导。备份已经使用的根盘要在关机后进行。Windows 启动脚本随包附带，本轮运行环境是 Linux 上的 QEMU TCG。[v0.7.0 发布包](https://github.com/559C6B224F60/resolute-rust-vm/releases/tag/v0.7.0)

# Ubuntu 兼容性的边界

**固定三种对照物。** v0.7 发布盘用于检出项目回归。Canonical 的 `ubuntu-base-26.04-base-amd64.tar.gz` 提供原始用户空间、包版本与 dpkg 数据库。Canonical Ubuntu Minimal `20261124` 云盘提供官方 Linux 内核上的独立行为对照。比较某个 ABI 或软件包时记下实际版本，必要时在官方对照机里装入与项目相同版本的样本。[Ubuntu Base 下载目录](https://cdimage.ubuntu.com/ubuntu-base/releases/26.04/release/) · [固定版本的 Ubuntu Minimal](https://cloud-images.ubuntu.com/minimal/releases/resolute/release-20261124/) · [26.04 内核发行说明](https://documentation.ubuntu.com/release-notes/26.04/changes-since-previous-interim/)

**当前来宾。** Asterinas 0.19.0 加项目补丁提供进程、虚拟内存、ext2 和 VirtIO。项目还提供 Rust UEFI 加载器、vDSO、静态 PID 1、Yash-rs、deb 解码、部分 dpkg 命令以及 debconf 和 xxHash 的 ABI 实现。原始 Base 包清单有 87 项，发布盘登记 88 项。APT、dpkg 写事务、glibc 与动态加载器、Dash/Bash 是现有兼容路径。Yash 还链接 musl。OVMF、QEMU 和架构汇编单列。`uname -r` 是向程序报告的 ABI 版本，内核身份以构建物和 `vm-status` 核对。

**两个独立的发布条件。** 一份报告检查所有来宾执行代码的来源，另一份报告检查 Ubuntu 行为。两份都通过才给相应功能配置签收。可以做到二进制接口兼容、接受相同包格式并保留 CLI 和路径。用 Rust 重建的程序需要自己维护二进制包、版本、签名和更新，成品是以 Ubuntu 26.04 为兼容目标的独立系统。Canonical 原包的签名只覆盖其发布的内容。

# v0.7 的实测基线

| 核查对象 | 交接依据 |
| --- | --- |
| 发布文件 | ZIP 为 64,732,342 字节，SHA-256 为 `2eaf875888c00109fe71de83290a5f44d13bcb708842f6477c606477811846fa`。与 GitHub Release 资产摘要一致，包内 101 项校验通过。 |
| 根文件系统 | 从 Canonical 签名校验的 Ubuntu Base tar 读取 dpkg status，再离线读取发布盘 ext2 的同一文件。87 项与 88 项分别匹配项目清单。两项本地库版本不同，一项本地包新增；相同包版本也可能含 diversion。 |
| 根盘与最低演示 | qcow2 文件长 44,171,264 字节，逻辑容量 2,216,689,664 字节。32 MiB 直接引导能执行管道、写文件、正常关机并在重启后读回。一次 `vm-status` 读到 MemTotal 26,644 kB、MemAvailable 12,200 kB。它们是该来宾的读数。 |
| 安装时还会运行哪些语言 | 从发布盘的 `/var/lib/dpkg/info` 实读 79 个 preinst/postinst/prerm/postrm/config 文件。75 个首行指向 `/bin/sh`，2 个指向 Bash，2 个指向 Dash。例如 `dpkg.postinst` 仍是 shell 程序。即使由 Rust 编写的 Yash 解释，这些程序的源码语言仍是 shell。 |
| 回归结果 | QEMU 10.0.13、TCG、x86-64。v0.7 的 14 个验收场景全部通过，含 96 MiB 本地签名仓库安装、64 MiB 本地 Hello、双核、恢复控制台和显式同步后的中断恢复。仅跑在独立写入层。 |

**官方对照盘也运行了相同的 Hello。** 在已验签的 Ubuntu Minimal 20261124 amd64、QEMU TCG、1 vCPU、1024 MiB、无网卡的测试机中，官方内核报告 `7.0.0-44-generic`。把同一份 `hello_2.10-5build1_amd64.deb` 放进本地 APT 缓存后，由官方 APT 安装、输出 `Hello, world!`，最后 `dpkg --audit` 为空。该对照盘的 APT 为 `3.2.1ubuntu0.1`，v0.7 基线的 APT 为 `3.2.0`。后续测试比较 APT 内部行为时，需要锁定相同包版本。

以后复测，在新解压的 v0.7 目录执行以下命令。两份 `.deb` 使用 `checks/archive-inputs.txt` 锁定的版本和摘要。宿主依赖由发布包 README 列出。网络测试在测试宿主的临时本地服务上完成。

```sh
sha256sum -c SHA256SUMS
python3 checks/acceptance.py minimal
python3 checks/acceptance.py all \
  --dpkg /path/to/dpkg_1.23.7ubuntu1_amd64.deb \
  --hello-deb /path/to/hello_2.10-5build1_amd64.deb
```

# 内核改动的设计

**第一处修正是创建用户任务时的内核栈分配。** `ostd/src/task/kernel_stack.rs` 申请带保护页的内核栈，物理帧段不足可返回 `NoMemory`。旧版 `kernel/core/src/thread/task.rs` 的 `create_new_user_task` 对 `TaskOptions::build()` 调用了 `expect("spawn task failed")`。这是源码确认的一条失败路径。发行记录中低内存 APT 异常的每一次具体成因仍须分别取证。

**先取得栈，再建立循环引用。** 在 OSTD 中申请有保护页的栈，成功后才用 `Arc::new_cyclic` 建立 Task 与 Thread 的弱引用。普通建任务和循环引用路径共用同一套上下文初始化。在 `PosixThreadBuilder`、线程克隆、进程克隆和首次启动 init 的调用链传播 `Result`。已有错误映射把物理内存不足变成 `ENOMEM`。子任务取得栈之后再写父进程请求的 TID，保持已有 PID 限额路径的 `EAGAIN`。这项改动的边界是可报告分配失败的用户任务栈，其他内核堆分配和内核线程各自需要审核。

**接下来的内存优化。** 比较内核可用物理页、最大可分配连续段、活跃任务数和栈使用高水位。未设置编译期参数时，这份 OSTD 源码默认每任务 128 个 4 KiB 栈页，并另留 4 个虚拟保护页；直接 Cargo 构建和上游 Makefile 可选用不同配置。先把真实构建输入写入记录。若剩余总页数充足而连续段不足，优先验证逐页分配、连续虚拟映射和中途失败的回收。若高水位证实有余量，再测缩小栈的独立改动，涵盖中断、双核和最深的文件系统调用链。

**供实现者复核的设计试验。** 在单独的源码树里，把分配失败传到调用者后，独立测试内核仅对指定探针模拟一次请求的栈分配失败。分别走进程与线程路径，均返回 `ENOMEM`，父进程提供的 TID 槽保持原值，随后普通进程和线程都能成功创建。该试验证明错误传播可行，64 MiB 真实仓库更新能力需要另测。另一次空目录构建发现宿主 `umask 077` 会导致 `dpkg-deb` 因控制目录为 `0700` 而拒绝打包。保留外层工作目录的私有权限、单独为镜像暂存设置 `022` 后，整盘构建成功。两项试验均用于后续实现的验收设计。

# 基线、内核和用户空间的后续工作

1. **把构建结果与测试对象绑定。** 从空目录用 `nightly-2026-07-21` 构建，保留使用的 Cargo.lock、Rust/链接器/QEMU 版本、目标参数、源码包摘要和 Ubuntu 原始输入。发布磁盘和新磁盘分别记录 SHA-256。原 `checks/acceptance.py` 从脚本自身路径定位镜像，直接在解压目录运行会测到随包的磁盘。新镜像的 UEFI、直接引导、vDSO、三个本地包都要来自同一批构建。EFI 与 vDSO 可独立逐字节比较；整盘还须解释 ext2 UUID、时间、日志等差异。

2. **给默认工作负载建立内存预算。** 固定 QEMU 机型、CPU 模型、加速器、网络和宿主并发。32 MiB 测 shell 与重启读回，48 MiB 测监督与恢复，64 MiB 测 UEFI 和本地 Hello，96 MiB 测签名索引、安装和包审计，256 MiB/2 vCPU 测时钟和并发。保留现有低内存 debconf 配置。把 64 MiB 联网更新列作独立扩展能力。每次改动记录同一工作负载的可用来宾内存最低采样值、宿主 QEMU 峰值 RSS、磁盘文件字节和逻辑容量。启动耗时同一条件至少跑五次，报告中位数和最慢一次。

3. **先证明写盘承诺，再迁移包事务。** 沿 `write`、`fsync`、目录项改名、virtio-blk flush 到宿主磁盘梳理次序。区分正常关机、已同步的数据、尚未同步的数据。对 `unpack` 和 `configure` 使用独立写入层，重启后检查已确认数据的摘要、`dpkg --audit`，在卸载的根分区副本上运行 `e2fsck -fn`。`qemu-img check` 只验证镜像容器。可恢复或可报告的错误应留给调用者处理。

4. **先替换 dpkg 的只读查询。** 下一批用户空间候选是 `dpkg-query -W` 的窄子集。固定 locale 和参数，用 `dpkg-query` 原版与 Rust 实现对比 stdout、stderr 和退出码。覆盖已安装、未安装、已删除保留配置、多架构、缺失字段及非 UTF-8 文件名涉及的相应操作。遇到未接管的格式在产生输出前切换回原版。随后按解包、配置、触发器、卸载推进写事务；每步要覆盖锁、conffiles、diversions、维护脚本和中断后的再次执行。[Debian 维护脚本规范](https://www.debian.org/doc/debian-policy/ch-maintainerscripts.html)

5. **分段重写 APT 与运行库。** 在固定的小型签名仓库中，对比 Rust 实现和 Ubuntu `apt-get -s` 的候选版本、依赖解算、下载摘要，再扩展到真实发行源。完整保留 `InRelease` 或 `Release.gpg` 的信任链、索引和包的哈希、有效期检查；签名验证器及加密库本身也进入 Rust 来源审计。`checks/elf-deps.tsv` 记录 v0.7 的 apt-get 有 16 个传递共享对象。为 glibc、musl 和动态加载器分别登记替换方案，按 ELF 解释器、符号版本、TLS、线程、信号、NSS、locale 和插件建立行为对照。通过后移除对应原版路径。

6. **逐步覆盖服务、桌面和整个发行包集。** 对 Ubuntu 26.04 指定日期的 `amd64` 与 `all` 包索引建立版本化总表，区分 `main`、`restricted`、`universe`、`multiverse`，登记每个被依赖的二进制包、来源包、测试和当前差距。以网络、证书、用户身份、设备和服务生命周期开始，再增加图形、音频和桌面会话。配置可以按需安装；全系统重写的总表中保留尚未完成的包。缺少可重建源或接口规格的固件与闭源部件单列阻塞。

# 实施记录

**第 01 轮已交付。** v0.7.0 原 ZIP 和包内 101 项校验通过，独立 qcow2 写入层复跑 32 MiB `minimal` 通过。关键执行链清单有 20 项，根盘清单有 1,994 个候选对象，另有 79 个维护脚本的逐项记录。32 MiB 直接引导验证了 SeaBIOS、VGA ROM 和 Multiboot DMA ROM，96 MiB UEFI 验证了 OVMF、ESP 加载器及内核入口。Rust 复位探针写入 RAM，串口无输出。独立汇编对照执行 `outb` 后输出 `X`。[第 01 轮清单、探针和日志](../01-来宾来源与复位试验/来源与复位可行性.md)

**第 02 轮已交付。** 在原 q35 配置下，15 字节的 Rust 探针从 `0xfffffff0` 冷启动。COM1 两次分别收到 `R` 和 `Z`，COM2 用例只在 COM2 收到 `Q`。每次 RAM 检查点都为 `0x52`，同号 RAM 地址为零。分开生成的两批复位代码逐字节一致。LLVM 的机器指令检查通过，目标对象无重定位和未定义符号。越界字节 256 被拒绝。[第 02 轮冷启动串口源码与证据](../02-冷启动串口/README.md)

编译链使用 `nightly-2026-07-21` 的 rustc 和 LLVM 22.1.8。宿主 Rust 扩展在 LLVM 指令选择后识别一个带常量参数的端口写调用，使用 `OUT8rr` 表示该操作，由 LLVM X86 后端编码。来宾源码没有手写汇编，ROM 打包只复制编译器输出。当前扩展只支持一个固定形状的无栈实模式函数和一次常量端口写调用。尚未实现动态参数、串口初始化、栈、模式切换或 Asterinas 引导。

**第 03 轮已交付。** 在 q35 实模式冷启动中，复位向量的 12 字节代码把 `ESP` 设为 `0x7000`。`0xfffffff6` 的近调用进入独立 Rust crate 编译的 `firmware_main`，运行地址为 `0xffff2000`。观察到 CS 隐藏基址为 `0xffff0000`、SS 基址为零，调用后 `ESP=0x6ffc`，栈上的段内返回地址为 `0xfffc`。函数写入 RAM 检查点 `0x53`，COM1 收到 `S`，COM2 为空。汇编器未提供来宾指令。栈赋值来自宿主 Rust 的 LLVM MIR 降低器，调用来自 LLVM，链接器用标准 `R_386_PC32` 解析跨对象引用。源码包复跑得到同样的字节，未对齐的 `0x7004` 栈位置被拒绝。[第 03 轮实模式栈与 Rust 函数交接源码及证据](../03-实模式栈与交接/README.md)

函数按约定不返回。这一轮验证的是一次带栈的实模式调用。初始化 UART、建立 GDT、进入保护模式和长模式、启动 Asterinas 仍各自需要验收。

**第 04 轮已交付，冷启动进入 32 位保护模式。** 同一 QEMU q35 从复位向量执行 12 字节入口，实模式 Rust 在 RAM `0x600` 建立三项 GDT。轨迹显示 `LGDT`、设置 `CR0.PE`、远跳转至 `0x08:0xffff3000`。QEMU 核对 `CR0=0x60000010 → 0x60000011`、`GDTR=0x0600:0x0017`、`CS=0x08`、`DS=ES=SS=0x10` 和 `ESP=0x7800`。独立编译的 32 位 Rust 函数写入 RAM 并只在 COM1 发出 `P`。独立构建重跑后，三段执行字节逐字节一致。目标 ELF 无未解析符号或重定位，编译阶段拒绝 RPL 错误的代码选择子。[第 04 轮 32 位保护模式源码与实测证据](../04-32位保护模式/README.md)

宿主 Rust 降低器使用 LLVM 22.1.8 的机器指令表达特权操作，来宾代码由 LLVM X86 后端生成。当前原型限定 q35、固定工具链及当前标记形状。分页、IDT、CPU 长模式和 Asterinas 引导待验证。

**M05 验收器修订。** 使用 QMP 取得完整页表物理内存及 GDT 留痕，拒绝意外映射和错误页权限。优化模式下的宿主测试以及模拟 QMP 正负用例通过。M05 仍待固定工具链编译和 QEMU 冷启动。[验证范围和复跑命令](../07-64位长模式/README.md#验收器修订记录)

**M05 模式切换修订。** LLVM 19.1.7 的机器指令验证复现了非入口机器块声明控制寄存器的错误。已拆分页表构造与独立的 32 位切换入口，并通过四段探针的机器指令验证、编码、链接和 ROM 布局检查。固定 Rust 与 LLVM 22.1.8 的正式来宾构建和 QEMU 冷启动仍待验证。[反汇编与范围](../07-64位长模式/evidence/llvm19-machine-check.txt)

**软件包只读查询。** 新增基于 Rust 的 dpkg-query -W 候选和独立对照工具。随包 Ubuntu 查询 ELF 实跑 20 项固定用例，并核对 v0.7 状态数据库的 88 个包。Rust 候选尚待编译和差分验证。[查询源码、测试及当前范围](../08-dpkg查询/README.md) · [整套系统差距](结项差距.md)

**内核交接的第一段。** 从 v0.7 盘恢复了实际内核 ELF，并重生发布的扁平镜像，逐字节一致。新增 Rust 的 fw_cfg 目录查找、加载边界和 Multiboot 信息编码候选，确定内核入口、BSS 范围和保留的信息页。真实来宾传输、清零和跳转仍需固定工具链及 QEMU。[内核交接与实测文件依据](../09-内核交接/README.md)

**fw_cfg 固件探针。** 接入从复位到保护模式的 Rust 探针，带有 DMA 签名及版本位图两个验收入口。真实 LLVM 后端验证了端口指令，链接和 ROM 布局检查通过。虚拟机内的 DMA 读回尚待实测。[探针与证据](../09-内核交接/README.md#fw_cfg-dma-固件探针)

**整段内核加载候选。** 加入从复位、fw_cfg 读取和边界校验，到 BSS 清零与 Multiboot 跳转的固件路径。实际 LLVM 指令测试复现并修复了交接寄存器被优化掉的问题。QEMU 到达内核及整盘日常使用仍需验收。[内核加载源码与证据](../09-内核交接/README.md#整段内核加载)

**2026-12-02 发布复核。** v0.8 发布盘和两种启动产物已核对。在取自盘内的用户空间中，89 项软件包清单一致，离线 APT 安装并清除了 Hello。修订了直接启动构建器的 ELF 架构识别，并给 Linux/Windows 启动入口增加 32 MiB 的 tiny 选项。Rust 查询候选可生成包名、版本、架构清单，并正确处理选项终止位置。固定原版的 30 个精确 CLI 用例通过。宿主缺少指定 rustc、llc 及 QEMU，严格长模式和原生 ARM64 的启动签收仍待完成。[发布盘复核](../06-独立构建试验/evidence/v08-host-verification.txt) · [查询用例](../08-dpkg查询/README.md)

**每轮交付后更新本节。** 记录通过的用例、产物链接、已知限制和下一项实施工作。

# 下一轮实施工单

**M05 源码候选已经保存在 [07-64位长模式](../07-64位长模式/README.md)。** 当前需要用固定工具链编译并跑完冷启动验收，之后再以通过的 M05 作为后续内核工作的起点。

**第 05 轮验证进入 64 位长模式。** 在第 04 轮的 32 位 Rust 入口上用 Rust 构造页表和长模式 GDT。明确映射低端 GDT、栈和页表区域，以及 q35 的高地址 ROM。先验证 CR4.PAE、CR3 与 EFER.LME，再开启 CR0.PG，远转移到 L=1 的代码段。验收要求执行独立编译的 x86-64 Rust 函数，用 QEMU 核对 EFER.LMA、RIP、RSP 与该入口独有的串口字节。

```codex-prompt
接手 Resolute Rust VM 第 05 轮。先从实施记录下载并复跑第 04 轮。实现 q35 上 x86-64 长模式交接。用 Rust 建立页表和长模式描述符，分别覆盖低端 RAM 与高地址 ROM。记录每一级页表、线性地址到物理地址的对应关系、CR4.PAE/CR3/EFER.LME/CR0.PG 的启用顺序和远转移目标。验证 EFER.LMA、CS.L、RIP、RSP 以及独立 x86-64 Rust 函数发送的串口标记。来宾保持无手写汇编和手工机器码。交付源码、复跑命令与实测日志，并更新本手册的实施记录。
```

## 后续架构顺序

先完成 x86-64 的全 Rust 可部署镜像，跑通固件、内核和用户空间的整套验收，并记录低内存实测。通过后再构建 ARM64，沿用通用 Rust 代码和兼容性用例，针对其启动、分页、中断和虚拟设备分别验收。
