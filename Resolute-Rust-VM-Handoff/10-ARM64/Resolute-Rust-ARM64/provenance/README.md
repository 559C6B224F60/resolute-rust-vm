# 从 Rust 源到 ROM

编译目标为 `aarch64-unknown-none-softfloat`。`rust-toolchain.toml` 固定 `nightly-2026-07-21`。本包从零重建了 `src/reset.rs` 和 `src/kernel.rs` 两部分，使用 rustc 提供的 LLVM 22.1.8 与 rust-lld。

| 进入来宾的内容 | 来源与核验 |
| --- | --- |
| 地址 `0x0` 的 16 字节复位代码 | rustc 从 `src/reset.rs` 生成 `firmware/reset.rust.ll`。宿主对栈建立和移交执行的 IR 形状逐项校验，映射至 LLVM `write_register` 和尾调用，生成 `reset.target.ll` 与 `reset.o`。构建检查只有设置栈、加载入口和尾跳转四条指令。初始 SP 为 `0x40400000`。 |
| 地址 `0x1000` 的 8,404 字节执行段 | `src/kernel.rs` 引入 `console.rs`、`rootfs.rs`、`block.rs`、`fdt.rs` 和 `hal.rs`。rustc 编译，rust-lld 以固定脚本链接。ELF 仅含一个只读、可执行 LOAD 段，无待解析的外部符号与重定位。交付文件保留对象、ELF 和两阶段 IR。 |
| 硬件操作 | RAM、PL011 和 VirtIO 使用 Rust `core::ptr` 的 volatile 访问。DMA 栅栏使用 `core::sync::atomic::fence`。等待串口使用 Rust 标准库目标内建 `__wfi`，其固定版本直接调用 `llvm.aarch64.hint(i32 3)`。构建拒绝来宾 IR 中的内联或模块汇编。 |
| 地址 `0x10000` 的字符串 | `data/messages.txt`，509 字节含终止符。 |
| 地址 `0x10400` 的根目录 | 从 `rootfs/` 生成的确定性 10,240 字节 ustar。包含目录和三个文本文件，普通文件权限为 0444。读取由来宾 Rust 代码完成。可用 `tar -tf firmware/rootfs.ustar` 在宿主独立查看。 |
| `notes.raw` | 8 个 512 字节扇区，首扇区有精确的卷签名，镜像初始为空。此盘作为数据设备连接。 |

构建和模型工具使用宿主 Python。QEMU 从本项目的 `-bios` ROM 开始执行，命令行可见每次运行的实际设备和镜像。ARM64 这条启动链使用自有 Rust 源码和目标编译器内建。Ubuntu 原版软件、其他架构的旧 ROM 与用户态程序都没有装入这个固件。

## 硬件约定

`virt-10.0`、Cortex-A53、1 vCPU、GICv2、虚拟化扩展关闭。QEMU 提供的设备树把 PL011 映射到 `0x09000000`，中断为 SPI 1，即 GIC 中断号 33。GIC 分发器地址 `0x08000000`，CPU 接口 `0x08010000`。固件打开接收中断，保持 CPU 异常屏蔽，串口 RX 的电平请求可以唤醒 WFI，随后读取数据寄存器。阻塞等待和唤醒均在 QEMU 中验收。

内存从 `0x40000000` 开始。固件从实际设备树查询启动内存；向低地址增长的栈预留 28 KiB，行缓冲与路径缓冲位于 `0x40401000` 起，DMA 队列在 `0x40410000` 起。驱动扫描 `0x0a000000` 起的 32 个 VirtIO MMIO 插槽，接受现代 MMIO、FLUSH、匹配签名和容量的可写记录盘。CRC32 覆盖代次、长度和文本。整机测试覆盖正常跨进程持久化及单记录损坏回退。宿主断电行为取决于宿主文件系统和存储设备。
