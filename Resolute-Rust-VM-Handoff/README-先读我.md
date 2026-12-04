# Resolute Rust VM 换电脑交接

本文保存原始交接历史。四盘的当前启动命令、下载校验与验收记录见[《快速上手与交付指南》](../快速上手与交付指南.md)。

## 当前开发版本

开发版本在 x86-64 兼容盘提供 `/usr/local/bin/resolute-apt-get`、`resolute-apt-cache` 和 `resolute-apt-helper`。系统的 `/usr/bin/apt-get` 继续提供 Ubuntu 原版 APT 的完整 CLI 和包管理语义。纯 Rust 微镜像在 `/usr/bin` 提供 Rust APT。

- 官方归档验签支持同一个密钥环中的多个 RSA 主公钥。源配置支持 `.list`、普通 Deb822 `.sources` 和显式 `Signed-By` 路径。
- 包索引下载、SHA-256 校验、gzip 解码和包查询分块处理。通过校验后原子替换索引。x86-64 内核实现 Ext2 的 `POSIX_FADV_DONTNEED`，APT 写回后可逐段清理页缓存。内核为 `exec` 进程提供 `AT_EXECFN`，供 Ubuntu Rust coreutils 读取执行路径。
- 兼容盘的 HTTPS 组件使用 rustls 和 RustCrypto，静态链接 musl。微镜像继续使用无 libc 的 HTTP 和本地文件传输。
- 纯 Rust dpkg 可解开单个受限大小的 `.tar.gz`、`.tar.xz` 和 `.tar.zst` 包成员。维护者脚本、触发器、完整 diversions 和任意 Ubuntu 动态程序支持仍待实现。
- Rust APT 的依赖解析支持 `Depends`、`Pre-Depends`、候选版本约束及替代项。虚拟包、复杂冲突求解、APT pinning 与升级事务仍使用兼容盘的原版 APT。

兼容盘使用 `14-Rust核心系统重写/build_v10.sh` 构建。纯 Rust 盘先运行 `12-Rust包管理与用户态/build_pure_rust_vm.sh`，再运行同目录的 `build_pure_rust_kernel.sh`。在挂载到 `/work` 的 `resolute-builder:m05` 容器里运行。首次构建需要 Cargo 注册表的访问权限和已校验的 Ubuntu Base。已缓存依赖可以通过 `CARGO_NET_OFFLINE=true` 离线使用。


> **v1.0 最新交接导航（优先阅读）**：
> - 继续开发接手提示词与 v1.0->v2.0 需求规范：[v1.0-继续开发交接提示词与需求规范](00-交接/v1.0-继续开发交接提示词与需求规范.md)
> - v1.0 全 Rust 重写交付与启动指南：[README-v1.0-全Rust重写交付与启动指南](../README-v1.0-全Rust重写交付与启动指南.md)
> - 最新交接手册与诚实边界：[全Rust重写交接手册](00-交接/全Rust重写交接手册.md) · [结项差距](00-交接/结项差距.md)
> - 语言占比实测报告：[language-share-v09-vs-v10.txt](14-Rust核心系统重写/evidence/language-share-v09-vs-v10.txt)

## 最新 x86-64 整盘启动（早期历史存档）

自有 Rust 固件已在 QEMU q35 中加载 v0.7 迁移盘，启动到 Ubuntu Base 26.04 用户态。40 和 48 MiB 分别通过登录、管道、写文件、关机及重启读回。默认使用 48 MiB，32 MiB 仍可进入 shell，但进程负载触发冻结内核的资源分配错误。

Linux x86-64 解压此 ZIP 后执行 `sh "09-内核交接/start-rust-x86.sh"`。首次启动会提取一份可写根盘，后续启动沿用它。[启动说明](09-内核交接/自有固件启动.md) · [实测记录](00-交接/自有固件整盘验收.md)

## 上一轮交接状态

用户已指定同时推进原生 ARM64。两种架构的完整 Ubuntu 行为与全来宾来源仍分别验收。当前可下载的 ARM64 原型用标准 Rust nightly 构建，1 vCPU、8 MiB 已在真实 QEMU 从复位走到串口。根目录能运行 `pwd`、`ls`、`cd`、`cat`，记录盘支持 `save`、跨进程重启 `load` 和损坏回退。默认闲时使用 WFI。展开 `10-ARM64/Resolute-Rust-ARM64.zip` 阅读其 README，Linux 运行 `sh start.sh`。

x86-64 M05 已通过原规定的固定工具链和 QEMU q35 32 MiB 冷启动；寄存器 RIP=`0xffff4010`、EFER=`0x500`，COM1 输出 `L`，核对了全部 2,560 个页表项。独立的保护模式交接路径也已通过两组 fw_cfg DMA 和真实 v0.7 内核入口，后者在 `0x01001248` 接收 Multiboot 交接。挂 v0.7 盘继续启动的试验进入内核错误栈，登录仍是下一项。交接包内保留了这组成功与失败的原始记录。

[ARM64 固件、源码与启动脚本](10-ARM64/Resolute-Rust-ARM64.zip) · [本次验收](00-交接/本次双架构验收.md)

本包包含可启动的 v0.7.0 原版发布包、M05 长模式实测、到 v0.7 内核的交接记录及 ARM64 原型。新电脑先打开本文，再读 [最新离线交接手册](00-交接/全Rust重写交接手册.md) 的「下一轮实施工单」。

## 解压后怎么用

| 包内文件 | 用途 |
| --- | --- |
| `Resolute-Rust-VM-0.7.zip` | 原版完整项目，含可启动 qcow2、固件、内核、源码、构建脚本和验收脚本 |
| `00-交接/` | 最新手册、工单和早期交接资料 |
| `01-来宾来源与复位试验/` | 可执行代码和维护脚本清单、复位探针、实测证据 |
| `02-冷启动串口/`、`03-实模式栈与交接/`、`04-32位保护模式/` | 已展开的各轮 Rust 源码、单独的复跑脚本、ROM 和 QEMU 日志 |
| `05-验收输入/` | v0.7 原测试所需的两个固定 Ubuntu 软件包 |
| `06-独立构建试验/` | 可选的构建目录权限修正、低内存栈分配错误处理补丁及其验收证据 |
| `07-64位长模式/` | M05 候选源码、ROM 构建和 QEMU 验收脚本 |

当前整体完成度与各项验收缺口见 [结项差距](00-交接/结项差距.md)。软件包兼容性候选与原版实测见 [dpkg 查询](08-dpkg查询/README.md)。

自有固件到 v0.7 内核的物理地址、Multiboot 入口与 Rust 交接候选见 [内核交接](09-内核交接/README.md)。

同项目另有可直接解压运行的 x86-64 v0.8 发布包。此交接保留用户的原版 v0.7 及固定输入。最新一次 v0.8 复核覆盖双 GPT、ext2、离线软件安装及启动架构检查，详情见[复核记录](06-独立构建试验/evidence/v08-host-verification.txt)。

## 启动原版虚拟机

Linux x86-64 安装 QEMU 后，在本交接包解压目录运行：

```sh
sha256sum -c SHA256SUMS
unzip Resolute-Rust-VM-0.7.zip -d resolute-v07
cd resolute-v07
sha256sum -c SHA256SUMS
sh start-linux.sh
```

Windows x64 安装 QEMU 后，解压内层原版 ZIP，双击其中的 `start-windows.cmd`。Windows 宿主本轮未复测。看到 `resolute#` 后可运行 `vm-status`。输入 `exit` 同步并关机。旧电脑已有个人数据时，先正常关闭旧虚拟机，再单独备份它使用的 `resolute-rust.qcow2`。

## 验证第 05 轮

开发验证用 Linux x86-64。上一轮固定环境是 nightly-2026-07-21、LLVM 22.1.8 的 llc、QEMU 10.0.13、GNU binutils 和 Python 3。源码包内含锁定配置与命令，首次装工具和解析依赖可能需要联网。先在交接包根目录运行：

```sh
rustup toolchain install nightly-2026-07-21 --profile minimal --component rust-src
sh "07-64位长模式/reproduce.sh" "$PWD/build-m05"
```

M05 固定构建和冷启动已通过。可按 [M05 说明](07-64位长模式/README.md) 构建，再用 QEMU 核对寄存器、RAM 和串口。本次完整输出位于 `07-64位长模式/evidence/q35-cold-boot/`。

可用现成 ROM 快速观察第 04 轮的串口输出。它在打印 `P` 后循环，按 Ctrl+C 停止。

```sh
qemu-system-x86_64 -machine q35 -accel tcg -cpu max -smp 1 -m 32 \
  -nodefaults -display none -vga none -nic none -monitor none \
  -bios "04-32位保护模式/evidence/bios.bin" -serial stdio
```

## 复跑原版完整验收

以下命令在解压出来的 `resolute-v07` 内运行。宿主还需要 `qemu-img`、`e2fsprogs`、Python 的 `pexpect` 和 OpenSSL。

```sh
python3 checks/acceptance.py minimal
python3 checks/acceptance.py all \
  --dpkg "../05-验收输入/dpkg_1.23.7ubuntu1_amd64.deb" \
  --hello-deb "../05-验收输入/hello_2.10-5build1_amd64.deb"
```

整盘从源码重建见原版 README 的「从源码重建」，以及 [可选补丁说明](06-独立构建试验/README.md)。Ubuntu Base、Rust 与 LLVM 宿主工具可从包内记录的来源获取。本次实测通过 x86-64 长模式和独立内核入口，完整系统的替换与兼容性继续按工单推进。
