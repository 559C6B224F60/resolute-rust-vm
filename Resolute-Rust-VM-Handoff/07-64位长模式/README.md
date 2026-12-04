# M05 · x86-64 长模式

本次使用固定 Rust nightly-2026-07-21、Debian LLVM llc 22.1.8、QEMU 10.0.13。核查输出见 [result.log](evidence/q35-cold-boot/result.log)，原始 trace、寄存器、页表和 ROM 在同一目录。以下早期记录保留当时的检查边界。

M05 的标准构建和 QEMU q35 冷启动已通过。本轮基于用户交接包的 M04。原版 v0.7 整盘、M04 已验证 ROM 和独立构建补丁沿用交接包内的文件。M05 的输出是启动固件探针。

| 阶段 | ROM 入口线性地址 | 工作 |
| --- | --- | --- |
| CPU 复位 | `0xfffffff0` | 执行 M04 复位入口 |
| 实模式 | `0xffff2000` | 执行 M04 过渡入口，建立 32 位 GDT |
| 保护模式入口 | `0xffff3000` | 装载 DS、ES、SS，建立 32 位栈，再转移到页表代码 |
| 页表构造 | `0xffff3200` | Rust 清空并填充页表、建立新 GDT 和检查点 |
| 模式切换 | `0xffff3f00` | 单基本块入口加载 GDT、CR3，启用 PAE、LME、PG 与 WP，并远跳到 64 位代码段 |
| 64 位入口 | `0xffff4000` | 独立 Rust 编译目标，写入 RAM 与 COM1，进入 HLT 循环 |

页表位于 `0x10000–0x14fff`，占 20 KiB。低端 2 MiB 用一张可写大页恒等映射，覆盖原有栈、GDT 与检查点。4 GiB 下方最后 64 KiB 用 16 张只读 4 KiB 页映射，覆盖固件 ROM。实验固件使用 QEMU `q35`、TCG、`-cpu max`、单核和 32 MiB 来宾内存。Rust 负责页表、描述符和入口逻辑。与 M04 一致，宿主 Rust 程序在 LLVM MIR 层将受限的硬件操作转换为编译器指令，随后由 LLVM 验证并生成对象文件。

## 本轮验证记录

- 原交接包 SHA-256 与 Drive 元数据一致。M04 所有文件的校验通过。内层原版 v0.7 发布包保持原始字节。
- 用宿主 LLVM 19 编译的独立占位对象，核对了实际 ELF32/ELF64 链接、固定地址、64 KiB ROM 拼装及填充。超出分区及出现意外的可分配 ELF 段时均被拒绝。
- 用合成监控记录验证了解析器，针对 LMA、CS.L、PAE、WP、RIP、RSP、HLT 的七种错误均被拒绝。Shell 与 Python 语法检查通过。
- 本环境的构建预检因缺少 `rustc` 停止，也缺少 `llc` 22.1.8 和 `qemu-system-x86_64`。当前没有 M05 来宾编译、QEMU 寄存器、串口或启动成功的实测日志。

## 验收器修订记录

- 统一使用带超时的标准输入/输出 QMP 通道。一次读取 20 KiB 物理页表，逐项核对 2,560 项，并保存原始转储。要求未用项为零、ROM 页只读，以及 CR4 处于四级分页模式。另核对完整 GDT 和启动轨迹的入口顺序。
- 移除验收路径上的 Python `assert`，避免在 `python -O` 或 `PYTHONOPTIMIZE=1` 下跳过校验。普通模式与优化模式下五项宿主测试通过。QMP 测试替身成功收集证据，并拒绝额外映射及失败的物理内存转储。该替身只模拟监控协议。
- 固定 Rust、LLVM 22.1.8 与 QEMU 仍不可用。M05 构建预检仍在 `Missing required tool: rustc` 处停止，冷启动实测待完成。

从交接包根目录可独立复跑宿主测试：

```sh
python3 -B "07-64位长模式/guest/test_verify.py"
python3 -BO "07-64位长模式/guest/test_verify.py"
```

[QEMU QMP 接口参考](https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html)

## 模式切换修订记录

LLVM 19.1.7 的机器指令验证器在代表性页表循环上拒绝了旧写法。CR0 和 CR4 被声明为循环及交接块的物理寄存器输入，而这些块都不是函数入口。已把切换代码移至独立的单基本块 Rust 入口；页表构造结束后跳到 `0xffff3f00`，只有该入口块声明这两个寄存器。

用同一 LLVM 的机器指令验证器和编码器验证了四段指令模板。链接后核对模式切换和 64 位入口的固定地址，两种 ELF 均无未解析符号和重定位，拼成了 64 KiB 测试 ROM。六个入口的顺序亦通过模拟 QMP 验收。后端试验使用代表性 LLVM IR，尚未编译实际 Rust 来宾或启动 QEMU。[机器指令与反汇编记录](evidence/llvm19-machine-check.txt)

## 构建和验收

使用 Linux x86-64、Rust `nightly-2026-07-21` 与 `rust-src`、LLVM `llc` 22.1.8、GNU binutils、Python 3、QEMU x86-64。以 M04 使用的 QEMU 10.0.13 为复现基准。解压后在交接包根目录执行：

```sh
sha256sum -c SHA256SUMS
rustup toolchain install nightly-2026-07-21 --profile minimal --component rust-src
sh "07-64位长模式/reproduce.sh" "$PWD/build-m05"
```

如果固定 Rust 和 LLVM 已就绪，可先编译、链接并打包。之后直接用同一输出目录进行冷启动验收：

```sh
sh "07-64位长模式/reproduce.sh" "$PWD/build-m05" --build-only
python3 "07-64位长模式/guest/verify.py" "$PWD/build-m05"
```

脚本默认校验并复用 M04 的两个对象，减少重复构建。设置 `M04_REBUILD=1` 可以从 M04 Rust 源码重建它们。用 `LLC=/path/to/llc` 指定 LLVM；M05 可用 `QEMU=/path/to/qemu-system-x86_64` 指定 QEMU。重建 M04 时也需要默认 QEMU 命令在 PATH 上。建议每次验证使用新的输出目录。

脚本先编译并检查 MIR、ELF、链接地址、未解析符号和重定位，再执行一个必须被降低器拒绝的错误选择子输入。QEMU 运行时必须按顺序经过表中的六个入口，同时验证 CR0、CR3、CR4、EFER、CS、RIP、RSP、HLT、实际页表内容以及 RAM 留痕 `TPL`。预期 COM1 只输出一个字节 `L`，COM2 无输出。

ARM64 排在 x86-64 全 Rust 镜像通过整套兼容性与低内存验收之后。当前只为 x86-64 验证这些入口、页表与 ROM。

[AMD64 架构手册，系统编程卷](https://www.amd.com/content/dam/amd/en/documents/processor-tech-docs/programmer-references/24593.pdf)
[官方 Rust 裸机 x86-64 目标规范](https://doc.rust-lang.org/stable/nightly-rustc/src/rustc_target/spec/targets/x86_64_unknown_none.rs.html)
