# Resolute Rust VM 第 02 轮实模式串口验证

QEMU q35 的 x86 CPU 从物理地址 0xfffffff0 复位，执行来自 Rust 编译流程的 15 字节代码，向 16550 串口发送第一个字节。来宾 Rust 源码未写汇编、操作码或预制机器码。宿主 Rust 编译阶段生成 LLVM Machine IR，LLVM 自身的 X86 后端编码指令。ROM 打包从编译对象原样取出 .reset，将该节放到 64 KiB ROM 的最后 16 字节。

## 结果

| Rust 参数 | RAM 0x500 | 同号 RAM 地址 | COM1 | COM2 |
| --- | --- | --- | --- | --- |
| 0x3f8 和 R | 52 | 00 | 52 | 空 |
| 0x3f8 和 Z | 52 | 00 | 5a | 空 |
| 0x2f8 和 Q | 52 | 00 | 空 | 51 |

每次均为独立 QEMU q35、TCG、单 vCPU、32 MiB 冷启动。未加载 OVMF、SeaBIOS、VGA ROM、网卡或项目内核。QEMU 执行跟踪包含复位首指令和 OUT。每个输出对象均通过 LLVM machine verifier，并且无未定义符号及重定位。合成 MIR 中超出 u8 的参数 256 被主动拒绝，未生成输出。

## 复跑

在 Linux x86-64 宿主准备 Rustup 的 nightly-2026-07-21 及 rust-src、LLVM 22.1.8 的 llc、QEMU 10.0.13、GNU binutils 与 Python 3。如果 llc 可通过 llc-22 调用，使用默认设置。第一次为自定义目标构建 core 时，Cargo 可能需要从 crates.io 读取工具链锁定的依赖。

```sh
rustup toolchain install nightly-2026-07-21 --profile minimal --component rust-src
sh reproduce.sh /path/to/new-output
```

如果 llc 位于其他目录，可用 `LLC=/absolute/path/to/llc sh reproduce.sh /path/to/new-output`。本轮 llc 和 libLLVM 来自 apt.llvm.org 的 trixie 22 仓库，其签名指纹和包摘要见 evidence 工具链记录。[LLVM APT 仓库](https://apt.llvm.org/)

## 源码到机器码的过程

1. guest/src/lib.rs 在复位入口执行一次 Rust volatile RAM 写入，再以 `(u16, u8)` 调用 `resolute_port_out_u8`。
2. rustc 通过自定义 code16 目标生成 LLVM IR。llc 在指令选择后暂停，输出 before.mir。
3. compiler/lower_port_io.rs 是针对这个受限复位函数的编译器扩展。它识别具名调用和两个常量参数，移除普通 C ABI 的压栈和调用，从参数生成寄存器赋值及 LLVM X86 机器操作 OUT8rr。架构操作的编码由 LLVM 原有 X86 指令表定义。
4. llc 恢复编译，检查机器指令并生成 ELF 对象。Python 只复制 .reset 成品字节并发起 QEMU 验证。

[LLVM MIR 格式](https://llvm.org/docs/MIRLangRef.html) · [LLVM 22.1.8 的 X86 OUT 定义](https://github.com/llvm/llvm-project/blob/llvmorg-22.1.8/llvm/lib/Target/X86/X86InstrSystem.td#L109)

## 当前范围

宿主扩展基于 LLVM 22.1.8 的 MIR 文本，限制为一个 stackless 实模式函数、一个常量端口写调用和固定的入口/退出形状。它会拒绝其他形状。尚未实现 rustc 内建函数、动态端口与动态字节、串口初始化、IN、栈设置、CPU 模式切换或引导 Asterinas。COM1 与 COM2 的结果依赖本次 q35/16550 的复位配置。v0.7 的启动器和磁盘未纳入此试验。
