# Resolute Rust ARM64

这是面向低配虚拟机的原生 AArch64 裸机原型。单核、8 MiB 来宾内存即可启动。固件、串口控制台、只读根目录和 VirtIO 记录盘驱动均由本包的 Rust 来宾源码构建。压缩包带有成品 ROM、磁盘、启动脚本、完整源码和 QEMU 验收记录。

## 启动

宿主安装 Python 3 和包含 `qemu-system-aarch64` 的 QEMU。Linux、macOS 和 Windows 均提供启动入口，本次实际运行的宿主是 Linux x86-64。已验收 QEMU 10.0.13 和 10.0.2 的 `virt-10.0` 机型。启动预编译版本无需安装 Rust、KVM 或 ARM 硬件。

1. 将整个 ZIP 解压到可写目录。
2. Linux 或 macOS 进入其中的 `Resolute-Rust-ARM64` 目录，执行 `sh start.sh`。Windows 双击 `start-windows.cmd`，也可以在终端执行 `python run.py`。若 QEMU 安装在非默认位置，设置 `QEMU_SYSTEM_AARCH64` 指向它的可执行文件。
3. 在 `arm64>` 输入命令。`help` 显示所有命令。下面是一组可直接尝试的操作。

```text
mem
ls /
cd /etc
cat os-release
save hello-arm64
```

看到 `saved` 后按 Ctrl+C 退出，重新运行同一启动脚本，再输入 `load`，会读回 `hello-arm64`。`save` 保存一条可覆盖的 ASCII 短文本。整行输入最多 120 字节。记录盘 `notes.raw` 为 4 KiB，交替使用两个扇区，完成写入并执行 FLUSH 后才报告成功。备份时关闭虚拟机、复制 `notes.raw`，再次解压时保留个人副本。

`pwd`、`cd`、`ls`、`cat` 使用 ROM 内真实的只读 ustar 根目录。路径支持相对位置、绝对位置、`.` 和 `..`。可以编辑 `rootfs/` 中的文本并重新构建。`python3 run.py --no-disk` 可以体验只读控制台。`python3 run.py --ram 32` 将来宾内存调至 32 MiB。8、16、32、64 MiB 四档均经过整机短测。宿主运行 QEMU 和自身系统还需要额外内存。

## 当前可用范围

虚拟机从地址 0 开始执行自有固件，在没有操作时用 WFI 等待串口输入。串口命令都在固件的特权级内运行。当前可持久化一条短文本。运行标准 Ubuntu ARM64 应用仍需要 EL0 进程、Linux 系统调用、ELF 装载和运行库等实现。可写通用文件系统、网络包管理及完整发行版签收也仍在后续工单中。

## 重建与复验

在 Linux 上通过 rustup 安装项目固定的 `nightly-2026-07-21` 和裸机目标，然后运行以下命令。开发用宿主推荐 Python 3.11 或更新版本。

```sh
rustup toolchain install nightly-2026-07-21 --profile minimal --target aarch64-unknown-none-softfloat
python3 tools/build.py --out build
python3 tests/qemu_boot.py --rom build/resolute-arm64.rom --ram 8 --logs qemu-evidence
```

脚本使用固定 rustc 与其自带的 LLVM、rust-lld。也可设置 `RUSTC` 为已安装编译器的路径。`tests/qemu_boot.py` 在 POSIX 宿主使用 QMP 和独立串口管道，保留每次启动的命令、串口文本、寄存器和磁盘见证。`--idle-seconds 1` 额外采样 Linux 宿主的 vCPU 线程。独立的指令模型回归可通过 `python3 tests/rom_model.py` 运行，需要系统提供 AArch64 共享 libLLVM，或用 `RESOLUTE_LLVM` 指定其路径。

首次启动前可运行 `sha256sum -c SHA256SUMS`。使用后的 `notes.raw` 摘要会随记录更新。实测范围见 [验收记录](verification/RESULTS.md)，来宾可执行代码与镜像布局见 [来源说明](provenance/README.md)。
