# Resolute Rust VM 0.7 · Ubuntu Base 26.04 LTS

一台面向低配电脑的 x86-64 命令行虚拟机，默认 **1 个虚拟 CPU、96 MiB 来宾内存**。根文件系统会保存修改。系统使用 Ubuntu Base 26.04 软件包、定制的 Asterinas Rust 内核，以及静态链接的 Rust 首进程、Yash-rs shell 和软件包数据流解码器。软件包支持 Rust UEFI 引导和 QEMU 直接引导。

## 启动

解压到新的空目录。旧版本里已保存个人文件的 `resolute-rust.qcow2` 请单独保留。

| 宿主 | 操作 |
| --- | --- |
| Linux x86-64 | 安装 QEMU x86 系统模拟器。在 Ubuntu 宿主可用 `sudo apt install qemu-system-x86`。在解压目录运行 `sh start-linux.sh`。有 KVM 权限时自动使用硬件加速。 |
| Windows x64 | 从 [QEMU 下载页](https://www.qemu.org/download/) 安装 Windows x64 版，解压完整目录，然后双击 `start-windows.cmd`。脚本从 PATH 或 `%ProgramFiles%\qemu` 查找 QEMU。Windows 宿主尚未实机验证。 |

看到 `resolute#` 即可输入命令。本地控制台自动进入 root 账户。关机使用最外层 shell 的 `exit`，以便 PID 1 同步写盘。下次启动仍能读回自己的文件。

```sh
vm-status
yash3 --version
cat /etc/os-release
apt install /var/cache/apt/archives/hello_2.10-5build1_amd64.deb
hello
printf '%s\n' 'saved' > /root/note.txt
exit
```

启动脚本按来宾内存选择路径。64 MiB 起由 OVMF 从 `resolute-rust.qcow2` 的 EFI 分区运行 Rust 引导器；更低内存使用 QEMU 的 Multiboot 加载器读取同目录的 `resolute-kernel`。两条路径挂载同一块 2 GiB ext2 根分区，个人文件都写入 `resolute-rust.qcow2`。在 Linux 可用 `VM_BOOT=direct sh start-linux.sh` 或 `VM_BOOT=uefi sh start-linux.sh` 指定路径。Windows 命令提示符可先执行 `set VM_BOOT=direct` 或 `set VM_BOOT=uefi`。旧选项 `VM_BOOT=bios` 选择 QEMU 直接引导。请在关机后复制磁盘作为备份。

## 内存和网络

如果宿主特别缺内存，可先试 `VM_RAM=32 sh start-linux.sh`。在 32 MiB 下实测启动命令行、运行管道、写文件、正常关机并在重启后读回。安装软件建议使用默认配置。

在 Linux 上，`sh start-linux.sh low` 可以使用 48 MiB 命令行。Windows 命令提示符可用 `start-windows.cmd low` 进入低内存配置。来宾分配值不含宿主系统与 QEMU 进程本身的开销。默认关闭网络。需要连接时 Linux 使用 `VM_NET=nat sh start-linux.sh`，Windows 命令提示符先执行 `set VM_NET=nat`。网络测试覆盖来宾通过 NAT 从宿主服务下载软件包，未验证公网全量更新和发行版升级。

可选的 `fast` 配置使用 2 个虚拟 CPU、256 MiB 内存，适合并行任务。Linux 使用 `sh start-linux.sh fast`，Windows 使用 `start-windows.cmd fast`。测试确认来宾识别两个 CPU，两个并发校验任务均给出正确结果。未测量用户电脑上的加速比。

## Rust 覆盖范围

| 部件 | 实现与行为 |
| --- | --- |
| 引导 | `src/uefi-loader/` 是 6 KiB 的 x86-64 UEFI 应用。它从 EFI 分区加载内核 ELF、检查装载区域、将固件内存图和 ACPI 指针交给内核。退出固件引导服务后的 x86 模式切换使用少量汇编。低内存配置使用 QEMU 自带的 Multiboot 组件。两条路径均移除了 GRUB。 |
| 内核 | 基于 Asterinas v0.19.0 的进程、虚拟内存、ext2、VirtIO 和网络栈。补丁涵盖 ELF 初始栈的 `AT_EXECFN`、组件注册、普通进程的临时端口、磁盘 DMA 池和分批清零；还调整了管道分配、传统 BIOS 文本模式识别与脚本解释器的 `/proc/PID/exe`。 |
| PID 1 | `src/init.rs` 实现挂载、终端、回收子进程、同步写盘和关机。当主 shell 缺失或因信号退出时，PID 1 尝试启动 Dash 和 Bash 恢复控制台。PID 1 通过 x86-64 系统调用直接工作，使用 Rust core，内含少量入口及系统调用内联汇编，无 libc、堆分配器和动态加载器。首进程 ELF 从 529,160 字节缩至 17,016 字节。Yash 仍静态链接 musl。 |
| 内核提供的 vDSO | 本版用 Rust 实现 x86-64 时钟、时间和 CPU 查询，保留五个常用接口及其版本化别名。常用时钟读取内核共享页，根据序列号检测并发更新；进程时钟等通过系统调用取值。CPU 编号来自来宾内核。不提供 Intel SGX enclave 入口。 |
| Shell | Yash-rs 3.8.0 用于主控制台、root 的登录 shell 和系统 `/bin/sh`。镜像记录了 dpkg 本地 diversion，原版 Dash 软件包拥有的链接转存到 `/usr/bin/sh.distrib`。本版给 Yash 加入 Debian 维护脚本常用的函数局部变量声明 `local`，包括变量继承、嵌套函数和 `local -` 的选项恢复。需要 Bash 或 Dash 语法时，使用 `bash script.sh` 或 `dash script.sh`。 |
| 软件包归档 | `src/deb-stream/` 使用 Rust 解析 Debian 2.0 的 ar 容器，对普通文件的 `--fsys-tarfile` 和 `--ctrl-tarfile` 输出 tar 数据流。支持未压缩、gzip、XZ、Zstandard。dpkg 解包实际使用该路径。普通包的 `-f/--field` 也由 Rust 读取，可输出整个控制段、单个字段或多个字段。控制归档内存预算为 1 MiB。超出预算、非常规 tar 布局、其他调用和标准输入交给原版 `/usr/lib/resolute/dpkg-deb.distrib`。通过本地 dpkg diversion 保留该兼容路径。 |
| 软件包版本 | `resolute-dpkg-version` 接管正常入口 `/usr/bin/dpkg` 的常用版本比较与合法版本检查。处理 epoch、上游版本、Debian 修订、波浪号、任意长度数字段和空版本排序。非法输入的发行版诊断、罕见选项和写入事务由 `/usr/lib/resolute/dpkg.distrib` 执行。 |
| Debconf 客户端 | `libdebconfclient0 0.280ubuntu1+resolute1` 提供 Rust 编写的共享库，保留原 SONAME、三个导出入口、可变参数回调和 fd 3 通信。调用方仍通过 glibc 的 FILE、内存和格式化接口工作。连接提前结束时返回 100。本地包登记在 dpkg 数据库中。 |
| APT 使用的 xxHash 库 | `libxxhash0 0.8.3-2build1+resolute1` 保留原 SONAME 和全部 58 个导出符号，采用 `no_std` Rust 与锁定的 twox-hash 2.1.5。覆盖 XXH32、XXH64 和 XXH3 的单次与流式调用。x86-64 可按 CPU 和操作系统能力选用 SSE2 或 AVX2。库文件由 71,832 缩至 37,280 字节。仍通过 glibc 分配 C 接口的不透明对象。C 端应通过公开 API 创建、复制和释放流式状态。 |
| Ubuntu 命令与软件包 | Ubuntu 的 rust-coreutils 提供常用命令。APT、dpkg 事务管理器、glibc、兼容用 Bash/Dash 仍是 Ubuntu 原版。OVMF、QEMU 的直接引导组件和 musl 仍含其他语言实现。 |

Ubuntu Base 初始安装的 87 个软件包及版本列在 `checks/base-packages.tsv`，其中包含库、程序和数据包。交付磁盘实际登记 88 个已安装包，见 `checks/installed-packages.tsv`。对交付盘的 ELF 依赖核对见 `checks/elf-deps.tsv`。apt-get 直接或间接依赖 16 个共享对象，dpkg 事务后端依赖 5 个。此统计只覆盖链接声明，静态链接的库、脚本解释器、程序执行子进程和动态插件需要分别核对。

这是非官方实验构建，整套 Ubuntu 的 Rust 重写仍未完成。系统提供串口命令行。未验证桌面环境、任意 Ubuntu 软件包、VirtualBox、VMware 或生产用途。来宾的 `uname -r` 显示其 Linux ABI 版本，`vm-status` 显示实际内核。

## 实测

测试在 x86-64 Linux 宿主、QEMU 10.0.13、TCG 软件模拟下完成。每种故障都发生在独立的 qcow2 写入层，交付镜像保留干净的初始状态。

| 场景 | 验收结果 |
| --- | --- |
| 两条引导路径 | Rust UEFI 在 64、96、256 MiB 启动，覆盖磁盘写入与读回、64 MiB 命令行、96 MiB 安装 Ubuntu Hello、256 MiB 双核。QEMU 直接引导在 32 MiB 完成命令管道和文件持久化。实测这套 OVMF 固件在 32 MiB 没发现可启动设备，在 48 MiB 无法为 EFI 应用分配足够资源。 |
| EFI 损坏处理 | 核对交付盘里的 EFI 文件与构建结果逐字节相同。把临时写入层的内核 ELF 签名改坏后，引导器在交接给内核前返回错误。 |
| APT 签名仓库 | 96 MiB 下验证 APT 实际调用 Rust xxHash、验证签名、读取索引并下载和安装 Ubuntu Hello。仓库测试密钥临时生成。APT 拒绝签名已改动的元数据和与签名摘要不一致的索引。 |
| xxHash 原库对照 | 58 个导出符号名与 Ubuntu 包一致。9,425 次结果对照覆盖多种输入长度、32/64/128 位、分块流式更新、状态复制、带密钥和种子的模式、规范字节序和密钥生成。 |
| 软件包管理接口 | 对 Ubuntu 原版 dpkg 运行 3,390 组版本比较，核对输出、诊断和退出状态。对 16 个官方包运行 128 次控制字段查询。与原版共享库比对 8 组 Debconf 会话，含格式化参数、返回码、数据及文件描述符重定向。 |
| 本地软件包生命周期 | 原版 update-passwd 在 64 MiB 虚拟机里加载 Rust 共享库。两个本地包通过 dpkg 文件校验。移除版本比较包时恢复的 dpkg 与原版逐字节相同；重新安装后恢复 Rust 入口。 |
| 内核时间与 CPU 接口 | 在 48 MiB 单核和 256 MiB 双核下，分别对照进程实际映射的 vDSO 字节，确认 5 组版本化符号和别名。每种配置检查 8 个时钟各 128 次，并与直接系统调用比对。旧版单核测试曾返回 CPU 123，新版返回 0。 |
| 首进程监督，48 MiB | 回收退出的孤儿进程；主 shell 遇到终止信号后进入恢复控制台。恢复 shell 主动以状态 127 退出时，系统正常关机。 |
| 主 shell 缺失，48 MiB | 进入 Dash 恢复控制台。还原 Yash 后再次开机，恢复正常 Rust 登录。 |
| 基本软件安装，64 MiB | APT 安装原版 Ubuntu Hello，日志确认使用 Rust 解码软件包。重启后还能运行。 |
| 中断恢复，96 MiB | 软件已解包、尚未配置时，执行 sync 后强制终止 QEMU。重启核对文件 SHA-256，dpkg 找到悬挂事务，完成配置后审计为空。此项只验证显式同步的数据。 |
| 磁盘写满 | 将独立 4 MiB ext2 卷写满，得到 ENOSPC。释放空间后可以重新写入，原文件内容正确，宿主离线 e2fsck 通过。 |
| 权限和校验 | UID 65534 读取 root 的 0600 文件被拒绝。APT 对同一 HTTP 响应拒绝错误 SHA-256、接受正确值。截断的 deb 包被拒绝。 |
| 软件包兼容 | 对 16 个 Ubuntu 26.04 官方包分别比对 control、data 两个 tar 流，32 个 SHA-256 均与发行版 dpkg-deb 相同。另用 4 种压缩方式构建对照样本。 |
| dpkg 自身重装 | 在 96 MiB 来宾中重装官方 dpkg 1.23.7ubuntu1，运行原版维护脚本完成配置。Rust 解码器的哈希保持一致，再用 APT 安装 Ubuntu Hello 成功。 |
| 高性能预留 | 2 核、256 MiB 启动，来宾识别双核，两个并发哈希任务通过。 |

`checks/acceptance.py` 在 Linux 宿主用临时写入层复测，需 x86-64 Linux 的 Rust 编译器、QEMU、qemu-img、e2fsprogs、Python 3 和 pexpect。可运行 `python3 checks/acceptance.py`。完整检查可运行 `python3 checks/acceptance.py all --dpkg /path/to/dpkg_1.23.7ubuntu1_amd64.deb --hello-deb /path/to/hello_2.10-5build1_amd64.deb`。签名仓库测试额外使用 OpenSSL 生成临时签名。输入包的摘要保存在 `checks/archive-inputs.txt`。`checks/acceptance.txt` 记录交付版的实测结果。

0.5 曾在一次并行验收中观察到异常。那次测试里，单个来宾在重装 dpkg 后用 APT 安装 Hello 时输出寄存器信息并提前退出。对该场景单独复测四次均通过，尚未确定异常退出原因。

48 MiB 用于基本命令和故障恢复。日常安装软件建议使用默认的 96 MiB。32、64 和默认 96 MiB 配置省去 debconf 的可选预配置，dpkg 仍执行软件包维护脚本。0.6 与 0.7 开发构建曾在 96 MiB 下执行签名仓库安装时触发 Asterinas 创建任务失败后 panic。0.7 扩大省略预配置的内存范围后，该流程通过。64 MiB 已验证本地软件包安装，签名仓库的索引更新在同一内存下额外复测时仍触发内核 panic。联网更新建议使用默认的 96 MiB。内核创建任务失败时的 panic 仍需修复。APT 的初始缓存为 1 MiB，可增长。Rust 解码器根据来宾可用内存限制 XZ 字典和 Zstandard 窗口，大包可在增大来宾内存后重试。整套发行版升级与全部 Ubuntu 软件包兼容性仍待验证。

## 从源码重建

在 Linux x86-64 上准备 Rustup、QEMU x86 系统模拟器、Python pexpect、dpkg-deb、C 工具链、GNU tar、patch、curl、binutils、Python 3、dpkg-divert、mtools、qemu-img、支持从 tar 导入的 e2fsprogs。直接使用预制镜像只需 QEMU。可用 `python3 checks/uefi-integrity.py` 复测 EFI 文件和损坏内核处理，需要 qemu-io。

```sh
rustup toolchain install nightly-2026-07-21 --profile minimal --component rust-src --target x86_64-unknown-none --target x86_64-unknown-linux-musl
sh rebuild.sh
```

构建末尾在临时 QEMU 写入层中用 dpkg 安装三个本地软件包，配置成功后转换成独立磁盘。`userspace/packages/` 附带这些 .deb。源码位于 `src/debconfclient/`、`src/pkg-version/` 和 `src/xxhash-abi/`。升级到更高版本的 Ubuntu 官方 libdebconfclient0 或 libxxhash0 时，APT 可按正常版本规则替换本地库。

脚本在全新的 `rebuild-output/image/` 写出系统磁盘、Rust EFI 应用和 `resolute-kernel`。把新系统磁盘、`resolute-kernel`、启动脚本和 `firmware/` 放入同一个新目录即可启动。源码树中的 `kernel/` 保存上游内核、补丁、锁定的 Git 依赖及新 vDSO 的完整源码；`userspace/yash-3.8.0-src.tar.gz` 含 shell 源码、Cargo.lock 与离线构建所需的全部 Cargo 依赖。`userspace/yash-debian-local.patch` 保留本版 shell 修改，`userspace/deb-stream-vendor.tar.gz` 保存软件包解码器的锁定依赖及许可证。构建内核及获取 Ubuntu 发行文件时仍需联网。首次启动前可在解压目录用 `sha256sum -c SHA256SUMS` 检查文件。

## 来源与许可

- Ubuntu Base 26.04 的 AMD64 发行目录：[Canonical CD Image](https://cdimage.ubuntu.com/ubuntu-base/releases/26.04/release/)。
- Ubuntu 示例软件包：[GNU Hello 的 Ubuntu 软件包目录](https://archive.ubuntu.com/ubuntu/pool/main/h/hello/)。
- 内核版本和完整开发历史：[Asterinas v0.19.0](https://github.com/asterinas/asterinas/releases/tag/v0.19.0)。内核补丁沿用上游对应文件许可。
- 交互与脚本解释器采用 [Yash-rs](https://magicant.github.io/yash-rs/) 发布包 yash-cli 3.8.0。GPL-3.0-or-later 许可证及锁定的依赖源码随包附上。
- x86-64 vDSO 的 Rust 源码、链接布局和符号表见 `kernel/vdso/`。MIT 许可。构建脚本从源码生成内核嵌入的共享对象。0.4 的预制镜像按固定大小替换 0.3 内核里的旧 vDSO，其余内核机器码沿用 0.3。已测试该交付镜像。0.6 从这份内核 ELF 分别制作两种启动格式，并重编验证了 EFI 加载器。整条上游内核构建链未从空目录复跑。
- OVMF 固件来自 Debian 的 [edk2 源码包](https://sources.debian.org/src/edk2/)。具体二进制包版号及许可证见 `licenses/`。新引导器按 [UEFI 2.11](https://uefi.org/specs/UEFI/2.11/) 和 [Multiboot2](https://www.gnu.org/software/grub/manual/multiboot2/multiboot.html) 交接内核。
- 新增 PID 1、软件包数据流解码器、启动脚本和构建工具采用 MIT 许可，见 `licenses/Resolute-MIT.txt`。

- xxHash 的 C 接口和算法见 [xxHash 0.8.3](https://xxhash.com/doc/v0.8.3/xxhash_8h.html)。Rust 实现使用同包锁定的 twox-hash 2.1.5 源码及 MIT 许可证。签名仓库夹具的格式见 [RFC 9580](https://www.rfc-editor.org/rfc/rfc9580.html)。
