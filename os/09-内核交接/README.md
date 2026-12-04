# 自有固件到内核的 Multiboot 交接

## 最新整盘进展

新固件已启动 Asterinas 和盘内 Ubuntu Base 26.04。Rust 固件在 q35 上配置 VirtIO PCI 地址，重定位 QEMU ACPI 表并填写 EBDA 指针，再启用 xAPIC 后移交原内核。40 和 48 MiB 短测通过管道和跨进程磁盘持久化，32 MiB 仍存在低内存故障。

[启动入口及复验](自有固件启动.md) · [完整验收记录](../00-交接/自有固件整盘验收.md)

本次已完成固定工具链构建、实际 q35 上的两组 DMA 和整段 v0.7 内核加载。证据在 `evidence/q35-dma/`、`evidence/q35-kernel-entry/`。继续带根盘启动出现内核栈回溯，见 `evidence/q35-root-boot/`。以下各阶段原始记录包含前期源码候选的状态。

v0.7 的原生内核文件使用 Multiboot v1 的扁平镜像格式。Asterinas 0.19.0 的 BIOS 兼容入口以 **32 位保护模式**运行，自行建立进入长模式所需的页表。M05 的冷启动长模式探针与这里的 32 位交接是两条独立的验收路径。交接直接从保护模式进入现有内核入口，无需让探针先进入长模式再退出。

| 项目 | v0.7 实测文件值 |
| --- | --- |
| 扁平镜像 SHA-256 | `38093924093b7dd9ca65bd98c4e13bfa5028188c3fbdf3f0c80cccb65b381e62` |
| 文件映射范围 | `0x01000000–0x0156d914`，上界不含，共 5,691,668 字节 |
| BSS 范围 | `0x0156d914–0x01574800`，上界不含，需清零 28,396 字节 |
| 内核入口 | `0x01001248`，与 ELF 的 `__multiboot_boot` 一致 |
| Multiboot v1 寄存器 | `EAX=0x2badb002`，`EBX` 指向 Multiboot 信息结构 |
| 本候选的信息页 | `0x18000–0x19000`，避开 M05 的固定页表地址 |

本轮实际从原始 QCOW2 的 GPT/FAT32 ESP 读取了 `/kernel`。其 ELF SHA-256 为 `27cbb0823e37afd7d142ed3e437f95ce5f95402ed7c547b4a54070f8da643169`。以随盘转换器重新生成扁平镜像，结果与发布文件逐字节一致。反汇编确认了 32 位入口读取的 Multiboot 魔数及寄存器。

新 Rust 库无第三方依赖。它从 fw_cfg 目录查找内核及 E820 描述符，校验镜像头和文件长度、BSS 和入口边界、可用物理内存，并在一页中编码 Multiboot 信息。它还为整段内核准备一次 fw_cfg DMA 读取所用的描述符，供后续接到虚拟设备。命令行沿用原版直接启动的根盘及串口参数。E820 输入需覆盖 q35 低端常规 RAM，且不得包含互相重叠的条目。输出保留信息页和 639 KiB 到 1 MiB 的 BIOS 区间。

## fw_cfg DMA 固件探针

探针沿用从复位进入保护模式的启动链，接着提交位于 `0x19000` 的 DMA 描述符。它在等待状态时用有界循环。DMA 完成且 `0x19100` 的四字节结果等于 `QEMU` 时，来宾写入内存检查点并在 COM1 输出 `D`。第二个构建读取同一设备的版本位图，必须产生 `E`。QEMU 验收脚本同时检查保护模式、DMA 完成状态、目标内存、串口和启动顺序。

LLVM 19.1.7 的机器指令验证器实际通过了本探针的端口写入模板。生成的 `outl` 先写 `0x514`，再写 `0x518` 触发传输。ELF 链接、64 KiB ROM 拼装和模拟 QMP 的正负路径已核对。模拟监控未执行任何来宾指令。[端口编码和验证范围](evidence/fwcfg-dma-llvm19.txt)

当前宿主验证覆盖真实内核镜像、其入口和探针的指令模板。固定 Rust/LLVM 编译和 QEMU 尚不可用。DMA 读回、E820 实机采集、ACPI 表搬移、内核拷贝与 BSS 清零、PCI/VirtIO 初始化、实际跳转仍待实测。

## 整段内核加载

新增独立固件路径，从实模式进入保护模式，随后用 fw_cfg 读取目录、E820、镜像头和整个 v0.7 内核。它只在检测到 DMA 完成且加载结果的镜像头与预先校验一致后清零 BSS、生成交接见证并转移控制。错误时在串口输出 `F` 后停机。该固件与 64 位长模式探针共享前段入口，构建这条路径只需生成用到的入口对象。

LLVM 19.1.7 机器指令测试发现优化器会把跳转前的 Multiboot `EAX`、`EBX` 赋值移除。修复后，实际编码保留了魔数和信息页地址，构建脚本也会拒绝缺少这两项的反汇编。代表性对象通过了机器指令验证、链接和 64 KiB 拼装。[机器指令验证记录](evidence/kernel-loader-llvm19.txt)

装有固定工具链和 QEMU 的宿主可以执行：

~~~sh
sh "09-内核交接/guest-loader/reproduce.sh" "$PWD/build-kernel-entry"
~~~

这个验收只验证真实 QEMU 是否到达 v0.7 内核入口，并检查来宾内存中的启动信息。完整登录、网络包操作、存盘和正常关机另在最小整盘验收中执行。本环境尚未编译这份完整 Rust 固件，也未启动 QEMU。

## 复跑

从交接包根目录验证随包的真实内核输入：

~~~sh
python3 -BO "09-内核交接/check_handoff.py"
~~~

有支持 Rust 2024 的工具链时，编译宿主驱动，用两档内存和五个异常输入检查交接计划：

~~~sh
cargo build --manifest-path "09-内核交接/Cargo.toml" --locked --offline --release
python3 -BO "09-内核交接/check_handoff.py" \
  --planner "09-内核交接/target/release/resolute-kernel-handoff"
~~~

复跑固件探针的签名和版本位图两例：

~~~sh
sh "09-内核交接/guest-dma/reproduce.sh" "$PWD/build-dma"
~~~

探针工具链沿用 M05。仅构建 ROM 时在最后添加 `--build-only`。

[Multiboot 规范](https://www.gnu.org/software/grub/manual/multiboot/multiboot.html)  
[QEMU fw_cfg 目录及 DMA 规范](https://www.qemu.org/docs/master/specs/fw_cfg.html)
