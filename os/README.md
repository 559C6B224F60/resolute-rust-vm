# `os/` 核心模块索引

本目录保留了项目从“裸机复位探针”到“全栈 Rust Ubuntu 26.04 虚拟机”的完整演进链条与源码（保留 `01-*`–`15-*` 编号目录以维持内部 Cargo 路径依赖与构建脚本稳定）：

| 目录 | 阶段与核心职责 |
| :--- | :--- |
| `01-来宾来源与复位试验/` | x86 冷启动复位向量探针与 Ubuntu 根文件系统盘点工具 |
| `02-冷启动串口/` | Rust 16 位串口输出与寄存器/端口 lowering 验证 |
| `03-实模式栈与交接/` | 实模式栈布局与固件阶段交接 |
| `04-32位保护模式/` | 16 → 32 位保护模式切换验证 |
| `05-验收输入/` | 上游 `dpkg` 基准测试输入夹具 |
| `06-独立构建试验/` | Asterinas 独立构建与内核栈/页分配边界补丁 |
| `07-64位长模式/` | 32 → 64 位长模式页表与切换 ROM |
| `08-dpkg查询/` | 早期只读 `dpkg-query` Rust 兼容性实验 |
| `09-内核交接/` | 自有 Rust BIOS 固件（ACPI / fw_cfg / VirtIO-blk DMA 加载器） |
| `10-ARM64/` | ARM64 早期裸机引导与设备树原型 |
| `11-深层内核与超轻量x86/` | Asterinas x86-64 深度内核补丁（去汇编启动头、自适应堆/块池、ext2 流式回收、CMOS RTC、有界 I/O） |
| `12-Rust包管理与用户态/` | `vm-init`、`resolute-rescue`、`resolute-dpkg`、`resolute-dpkg-pure`、`resolute-dpkg-query`、`resolute-corebox` 与极简盘构建脚本 |
| `13-ARM64内核与EL0用户态/` | ARM64 EL1→EL0 纯 Rust 微内核（含 PL031 RTC、VirtIO-net/`smoltcp`、非写回 MMIO）及 Asterinas ARM64 补丁（`FEAT_PAN`、`ic ialluis`、自适应块缓存） |
| `14-Rust核心系统重写/` | `resolute-nostd-core`（OpenPGP/SHA/GZIP/Regex）、`resolute-apt`、`resolute-gpgv`、`resolute-tar`、`resolute-https-pure`（零 libc TLS 1.3）、`resolute-sysbox`、语言占比审计与压测脚本 |
| `15-生产级可用性-x86_64/` | x86-64 v3.0 宿主控制桥（`launch.sh` / `host_control.py`）、`vm-share`、`vm-service`、`apt` 前端、`vm-doctor`、`vm-top`、`tty-resize`、`vi`、`fetch`、VT100 行编辑 |
| `15-生产级可用性-arm64/` | ARM64 v3.0 宿主控制桥（`run_guest.py` / `share_bridge.py`）、ARM64 零 libc TLS 1.3 移植、`vm-share`、`vm-maint`、`vm-init` 服务守护、VT100 行编辑与 `vi` |
