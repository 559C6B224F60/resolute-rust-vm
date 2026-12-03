# Resolute Rust VM · 下载

所有发行包通过 GitHub Releases 公开下载，**无需登录**。

## v1.0 · 全 Rust 核心系统重写（最新）

- 发行页：<https://github.com/559C6B224F60/resolute-rust-vm/releases/tag/v1.0.0>
- 直接下载：<https://github.com/559C6B224F60/resolute-rust-vm/releases/download/v1.0.0/Resolute-Rust-VM-v1.0-HandoffV1.00.zip>

```
文件      Resolute-Rust-VM-v1.0-HandoffV1.00.zip
大小      115,689,795 字节（110.3 MiB）
sha256    7bec42e9d39f56ffb0a8f33988304e5d02fd2109fa717df3d8c4f229e4ac6fd4
```

外层包内含：

| 内容 | 说明 |
| --- | --- |
| `Resolute-Rust-VM-v1.0-Handoff.zip` | 完整交接包（949 个文件），sha256 `410fe76b3f243de082c2a97efe8a29a03e3dcb088741cdecf81c2d14ebd0b771` |
| `start-macos-x86-ubuntu.sh` | 启动 `resolute-v10-x86_64`（Ubuntu 26.04 兼容） |
| `start-macos-x86-pure-rust.sh` | 启动 `resolute-pure-rust-x86_64`（纯 Rust 零 libc） |
| `start-macos-arm64.sh` | 启动 `resolute-v10-arm64`（Apple Silicon HVF） |
| `Resolute-Rust-VM-v1.0-Handoff.zip.sha256` | 内层包校验值 |

```sh
unzip Resolute-Rust-VM-v1.0-HandoffV1.00.zip -d resolute-v1.0
cd resolute-v1.0
unzip Resolute-Rust-VM-v1.0-Handoff.zip
brew install qemu                 # Linux: sudo apt install qemu-system-x86 qemu-system-arm
./start-macos-x86-pure-rust.sh
```

启动脚本按 `脚本目录/Resolute-Rust-VM-Handoff/<镜像目录>` 定位磁盘，因此**内外两层都解压到同一目录**即可直接运行。

包内逐文件校验见 `Resolute-Rust-VM-Handoff/SHA256SUMS-v1.0`（仓库内同名文件可直接比对）。

## v0.7 · Ubuntu Base 26.04 LTS

- 发行页：<https://github.com/559C6B224F60/resolute-rust-vm/releases/tag/v0.7.0>
- 直接下载：<https://github.com/559C6B224F60/resolute-rust-vm/releases/download/v0.7.0/Resolute-Rust-VM-0.7.zip>

```
文件      Resolute-Rust-VM-0.7.zip
大小      64,732,342 字节（61.7 MiB）
sha256    2eaf875888c00109fe71de83290a5f44d13bcb708842f6477c606477811846fa
```

v0.7 包的逐文件清单为仓库根目录的 [`SHA256SUMS`](SHA256SUMS)，说明见 [docs/README-v0.7.md](docs/README-v0.7.md)。

## 校验示例

```sh
# macOS
shasum -a 256 Resolute-Rust-VM-v1.0-HandoffV1.00.zip
# Linux
sha256sum Resolute-Rust-VM-v1.0-HandoffV1.00.zip
# Windows
certutil -hashfile Resolute-Rust-VM-v1.0-HandoffV1.00.zip SHA256
```

解压后可在包内执行 `shasum -a 256 -c SHA256SUMS-v1.0` 逐项核对。
