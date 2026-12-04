# 架构剖析

Resolute Rust VM 将“保留 Ubuntu 26.04 生态兼容性”与“全栈 Rust 轻量化”拆分为两条互补交付线（x86-64 与 ARM64 各一套兼容版 + 一套零 libc 极简版），共享底层密码学、包管理与宿主机控制桥设计。

## 1. 固件与引导层

- **x86-64 三路引导**：
  - **Rust BIOS**（`os/09-内核交接/`）：自研 16→32→64 位 Rust 固件，通过 QEMU `fw_cfg` 与 VirtIO-blk DMA 直接交接内核，离线冷启动仅需 12–24 MiB 内存。
  - **UEFI**（`BOOTX64.EFI` + `OVMF`）：支持标准 UEFI 启动路径并校验内核完整性。
  - **Direct Boot**：用于 NAT 联网、`VM_SHARE` 文件桥与 `--run` 自动化控制通道。
- **ARM64 两路引导**：
  - **极简版**（`resolute-arm64-v02.rom`）：`74 KiB` 纯 Rust EL1→EL0 微内核 ROM，直接加载 `rootfs.ext2` 中的静态 AArch64 ELF，Apple Silicon HVF 下 `0.172 s` 完成冷启至关机。
  - **Ubuntu 兼容版**（`resolute-arm64-kernel` + `vdso_aarch64.so`）：`2.98 MiB` 裁剪版 Asterinas AArch64 内核，通过 `virtio-console` (`hvc0`) 与 `virtio-blk` 启动完整 Ubuntu 26.04 根文件系统。

## 2. 内核层关键工程突破

### ARM64 Apple Silicon HVF 硬件兼容性（`os/13-ARM64内核与EL0用户态/`）
1. **非写回单寄存器 MMIO**（`src/hal.rs` 与 `asterinas/hvf-arm64.patch`）：禁止 LLVM 对设备地址生成 post-indexed writeback 指令（如 `ldr w8, [x9], #0x200`），避免 ARMv8 Stage-2 Data Abort 触发 `ESR_EL2.ISV = 0` 导致 QEMU HVF `Assertion failed: (isv)` 崩溃。
2. **指令/数据缓存一致性**：在映射或修改用户态可执行页（`ELF`/`vDSO`/`mprotect`）前执行 `dc cvau` + `dsb ish` + `ic ialluis` + `isb`。
3. **`FEAT_PAN` 死循环修复**（`asterinas/pan-arm64.patch`）：在 `bsp_boot.S` 检查 `ID_AA64MMFR1_EL1[23:20]`，仅在支持 `FEAT_PAN` 的 CPU（如 Apple Silicon `-cpu host` 及 QEMU `-cpu max`）上启用 `SCTLR_EL1.SPAN` 并执行 `msr pan, #0`，彻底解决 EL1 `__memcpy_fallible` 访问用户页引发的无限权限异常循环，同时保持对 ARMv8.0（Cortex-A53/A72）的兼容。
4. **PL031 硬件时钟**：开机读取 QEMU `virt` PL031 `RTCDR` 初始化系统 UTC 时间，保障公网 TLS 1.3 证书有效期校验。

### x86-64 / ARM64 高配并发稳定性（`os/11-深层内核与超轻量x86/`）
- **自适应内核堆与块缓冲**：`<= 64 MiB` 来宾维持 `256 KiB` 极简每方向 I/O 池；`>= 128 MiB` 时按物理内存动态扩展块缓冲与内核堆容量，并将大块流式 I/O 分块并回收 ext2 缓存页（`zz-x86-slab-rtc.patch`、`zz-x86-bounded-io.patch`、`zzz-x86-stream-cache.patch`），彻底消除 `512 MiB / 1024 MiB` 4 核并发写入 + 装包时的 `0x200000` 大槽位分配失败。

## 3. 用户态、包管理与宿主机控制桥

- **零依赖核心库（`os/14-Rust核心系统重写/resolute-nostd-core/`）**：提供匿名 `mmap` 分配器、SHA-256/512/MD5/CRC32、OpenPGP v4 RSA 验签、DEFLATE/GZIP、ERE/BRE 正则引擎。
- **包管理全链路**：`resolute-apt`（Deb822 + 依赖解析 + 流式进度）+ `resolute-gpgv`（标准 `[GNUPG:]` 状态流）+ `resolute-https-pure`（纯 Rust TLS 1.3，支持双架构极简盘与兼容盘）+ `resolute-dpkg` / `resolute-dpkg-pure`（维护脚本、触发器、diversions、XZ/Zstd 8 MiB 窗口解压）。
- **生产级控制桥（`os/15-生产级可用性-{x86_64,arm64}/`）**：
  - `VM_SHARE`：宿主机回环随机端口 Python3 HTTP 文件桥，使用单次随机会话 Token 鉴权，QEMU 退出时 `trap` 自动清理；来宾内通过 `vm-share ls|pull|push|sync` 流式同步并逐文件校验 SHA-256。
  - `vm-init` & `vm-service`：PID 1 自动挂载 `/dev/vdb` 至 `/data`、收割僵尸进程、管理后台服务并在关机前依次 `SIGTERM` → 宽限 → `SIGKILL` → `sync` → `umount`。
  - 交互终端：兼容盘提供 `yash3` 持久化历史、`apt`、`vm-doctor`、`vm-top`、`tty-resize`；极简盘提供按 `isatty(0)` 激活的 VT100 行编辑、Tab 补全与零 libc 全屏 `vi`。
