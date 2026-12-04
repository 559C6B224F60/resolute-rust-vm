# 实测验收与基准汇总

所有原始日志均保留在 [tests/evidence/](../tests/evidence/)。

## 1. Apple Silicon 真机 HVF & 公网 TLS 1.3 实测

在 macOS Apple Silicon 真机上（关闭代理环境变量，启用 `VM_SNAPSHOT=1`）对 v3.0.0 最终交付镜像实测（详见 [v3.0-macos-hvf-and-public-tls.log](../tests/evidence/v3.0-macos-hvf-and-public-tls.log)）：

| 测试项目 | 目标镜像 | 配置 | 实测结果 |
| :--- | :--- | :--- | :--- |
| ARM64 原生 HVF 冷启-执行-关机（5 次） | `pure-arm64` | `VM_ACCEL=hvf VM_RAM=8` | **中位数 `0.172 s`**（`0.165–0.178 s`） |
| ARM64 原生 HVF 冷启-执行-关机（5 次） | `ubuntu-arm64` | `VM_ACCEL=hvf VM_RAM=64` | **中位数 `0.344 s`**（`0.321–0.621 s`） |
| 公网 TLS 1.3 官方源拉取 | `ubuntu-arm64` | `VM_ACCEL=hvf VM_RAM=64 NAT` | 成功下载 `https://ports.ubuntu.com/ubuntu-ports/dists/noble/Release`（`254,968 B`） |
| 公网 TLS 1.3 零 libc `fetch` | `pure-arm64` | `VM_ACCEL=hvf VM_RAM=16 NAT` | 成功拉取 `https://example.org/` 完整 HTML |
| 公网 TLS 1.3 零 libc `fetch` | `pure-x86_64` | `VM_RAM=32 NAT` | 成功握手 `https://cloudflare.com/cdn-cgi/trace`（返回 `CF-RAY`） |
| 公网 TLS 1.3 官方源拉取 | `ubuntu-x86_64` | `VM_RAM=64 NAT` | 成功下载 `https://archive.ubuntu.com/ubuntu/dists/noble/Release` |

## 2. 功能、压测与零 libc 审计门禁

| 维度 | x86-64 实测（[v3.0-x86_64](../tests/evidence/v3.0-x86_64/验收结果.md)） | ARM64 实测（[v3.0-arm64](../tests/evidence/v3.0-arm64/README.md)） |
| :--- | :--- | :--- |
| **Ubuntu 包生态基线** | `acceptance.py` **14/14**、版本对照 **3,390/3,390**、`debconf` **8/8** | 32 MiB 官方签名 HTTP 与 64 MiB TLS 1.3 安装 `jq`/`tree`/`hello` |
| **高配并发压测** | `512 MiB` & `1024 MiB`（`4 vCPU`）4 路 32 MiB `dd` + 装包 + 重启 SHA-256 + `e2fsck -fn` | `512 MiB` & `1024 MiB`（`-cpu max` 开启 `FEAT_PAN`）4 路 32 MiB `dd` + 装包 + 重启 SHA-256 + `e2fsck -fn` |
| **低内存下限** | 兼容盘 `24/32/48 MiB` BIOS 启动；极简盘 **`12 MiB`** 管道 + 持久化 | 极简盘 **`8 MiB`** 冷启、DNS、TLS 1.3 签名装包、持久化 |
| **ELF / 指令审计** | 极简盘 14 个 ELF：`0 PT_INTERP / 0 UND / 0 libc/musl` | 极简盘 ELF 0 libc/musl；两套内核 0 写回 MMIO 指令 + `SCTLR_SPAN` |
| **生产级 UX 验收** | `VM_SHARE` 往返校验、`--run 0/42`、`/data`、`vm-service`、`tty-resize`、`vi`、PTY 行编辑 | `VM_SHARE` 往返校验、`--run 0/42`、`/data`、`vm-service`、`tty-resize`、`vi`、PTY 行编辑 |

## 3. 语言占比审计摘要（v2.0 封版审计基线）

见 [tests/evidence/v2.0/language-share.txt](../tests/evidence/v2.0/language-share.txt)：
- `pure-x86_64` 与 `pure-arm64` 根文件系统 ELF：**100.00% Rust**（`0` 非 Rust 可执行、`0` `.so`、`0` 脚本）。
- `ubuntu-x86_64` 与 `ubuntu-arm64` 可执行 ELF 去重 Rust 字节占比分别为 **63.42%** 与 **54.35%**（其余部分为支持官方 `.deb` 保留的 `glibc`/`PAM`/`perl-base` 运行库）。
