# Resolute Rust VM 第 04 轮 32 位保护模式

QEMU q35 单核、32 MiB、TCG 在冷启动时执行 64 KiB 试验 ROM。12 字节的复位入口建立实模式栈，调用 16 位 Rust 函数。该函数在低内存构造 GDT，再进入 32 位保护模式并跳到由另一个 Rust crate 编译的入口。COM1 收到一个字节 `P`，COM2 为空。

## 实测验收

| 检查项 | 结果 |
| --- | --- |
| 复位向量 | 首条指令在 `0xfffffff0`，实模式 Rust 入口在 `0xffff2000` |
| GDTR | 16 位代码执行 `lgdtl`，加载基址 `0x600`、界限 `0x17`。RAM 检查了空、代码、数据三个描述符 |
| CR0 | 从 `0x60000010` 到 `0x60000011`，只设置 PE，分页关闭 |
| 远跳转 | 实模式轨迹中的 `ljmpl` 加载 selector `0x08`，到线性入口 `0xffff3000` |
| 32 位寄存器 | `CS=0x08`，`DS=ES=SS=0x10`，代码段 D 位与栈段 B 位均为 1，`ESP=0x7800` |
| 来宾 RAM 与串口 | `0x500=0x54` 证明实模式 Rust 阶段执行，`0x504=0x50` 证明 32 位 Rust 入口执行。仅 COM1 输出 `0x50` |
| 负例 | 将代码选择子从 `0x08` 改为 RPL 为 1 的 `0x09`，编译阶段拒绝该输入 |
| 链接 | 三个独立的 Rust crate，最终 ELF 无未解析符号及运行时重定位 |

## 源码和运行地址

- `guest/entry` 使用 code16。ROM 偏移 `0xfff0` 是进入地址，由复位时 CS 隐藏基址映射到 `0xfffffff0`。
- `guest/transition` 使用 code16。ROM 与 CS 段内偏移均为 `0x2000`。Rust 构造平坦的 32 位代码与数据描述符并写入 RAM。GDTR 的 6 字节数据写到 `0x620`。描述符不需要用手工机器码生成。
- `guest/protected` 使用独立的 code32 目标。ROM 偏移是 `0x3000`，ELF 运行地址是 `0xffff3000`。切换加载平坦代码段后，EIP 指向这个线性地址。该函数设置段寄存器和栈，向 COM1 输出标记。
- `compiler/lower_mode.rs` 是运行在宿主的 Rust 编译扩展。它验证 LLVM MIR 中的调用和参数，用 LLVM 的机器操作表达 GDTR、CR0、远跳转、段寄存器和串口操作。LLVM 机器指令验证保持启用，执行字节由 LLVM X86 后端生成。ROM 打包只搬运编译产物。LLVM MIR 扩展仍依赖本轮固定工具链和有限的调用形状。[LLVM MIR 格式](https://llvm.org/docs/MIRLangRef.html) · [Intel 系统编程手册](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html)

## 复跑

Linux x86-64 宿主需要 Rustup nightly-2026-07-21 和 rust-src、LLVM 22.1.8 的 llc、QEMU 10.0.13、GNU binutils、Python 3。第一次为自定义目标构建 core 时，Cargo 可能需要读取工具链锁定的 crates.io 依赖。

```sh
rustup toolchain install nightly-2026-07-21 --profile minimal --component rust-src
sh reproduce.sh /path/to/new-output
```

默认调用 `llc-22`。其他路径可用 `LLC=/absolute/path/to/llc sh reproduce.sh /path/to/new-output` 指定。随附 evidence 目录有目标文件、链接图、双模式反汇编、实测寄存器、内存数据和复现输出。

当前范围是固定 q35 上的一次 32 位保护模式交接。尚未建立分页、PAE、长模式、IDT 和完整异常处理，也未启动 Asterinas。试验使用 QEMU 的高地址 ROM 映射与复位时的串口设置。
