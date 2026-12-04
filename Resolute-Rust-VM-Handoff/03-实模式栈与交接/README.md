# Resolute Rust VM 第 03 轮实模式栈与 Rust 函数交接

在 QEMU q35 冷启动中，虚拟 CPU 从 `0xfffffff0` 执行 12 字节复位代码，设置 `ESP=0x7000`，调用一个从独立 Rust crate 编译并链接到 ROM 偏移 `0x2000` 的函数。该函数在 RAM `0x500` 写入 `0x53`，并向 COM1 输出 `S`。

| 检查 | 实测 |
| --- | --- |
| 复位代码 | `0xfffffff0` 设置 ESP，`0xfffffff6` 执行编译生成的近 CALL |
| 目标地址 | `0xffff2000`，由复位时保留的 CS 隐藏基址 `0xffff0000` 加段内偏移 `0x2000` |
| 运行时栈 | SS 基址为零，调用后 ESP 为 `0x6ffc`，此处的 32 位返回地址为段内 `0xfffc` |
| 串口 | COM1 收到十六进制 `53`，COM2 无输出 |
| 原始目标文件 | `entry.o` 对 `firmware_main` 有标准 `R_386_PC32` 重定位 |
| 最终镜像 ELF | 链接后无重定位和未解析符号，函数体 15 字节 |
| 负例 | 把 MIR 常量改成未对齐的 `0x7004` 后，编译阶段拒绝，无输出文件 |

## 复跑

宿主需要 Rustup 的 nightly-2026-07-21 及 rust-src、LLVM 22.1.8 的 llc、QEMU 10.0.13、GNU binutils 与 Python 3。可用 `LLC=/absolute/path/to/llc` 指定 LLVM 工具。首次安装工具并构建自定义目标 core 时需要相应网络或缓存。

```sh
rustup toolchain install nightly-2026-07-21 --profile minimal --component rust-src
sh reproduce.sh /path/to/new-output
```

`guest/entry` 和 `guest/main` 是不同的 Rust crates。宿主 `compiler/lower_stack.rs` 把受限 stack marker 降低成 LLVM 的 ESP 赋值并保留 LLVM 原有的调用。沿用第 02 轮的端口写降低器，将它绑定到 `firmware_main`。所有来宾执行字节来自编译、链接的两个节。Python 将它们拷贝到相应 ROM 偏移并观察机器状态。

目前验证的是复位配置下的一次实模式调用。函数按约定不返回，返回地址记录用于证明调用和栈确实发生。尚未初始化 UART、建立 GDT/保护模式、启用长模式或运行系统内核。栈位于本试验规定的物理 RAM，后续固件需要正式的内存布局和栈容量。宿主 MIR 扩展仍绑定固定工具链和用例形状。

[LLVM MIR 格式](https://llvm.org/docs/MIRLangRef.html) · [Intel 系统编程手册](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html)
