# Resolute Rust VM v3.0 ARM64 验收

以 `4f8bbc339327ded52510a80a89bab21820e7cdd7` 为基线。Ubuntu 和极简版的包内哈希见仓库根目录的 `SHA256SUMS-arm64`。各功能测试使用发行镜像的临时副本或写入层。

| 验收项目 | 实测日志 |
| --- | --- |
| 原 Ubuntu 内核在 `CPU=max` 下挂起 | [基线串口](pan-baseline-cpu-max.log) |
| 两个内核的 HVF MMIO 形状、指令缓存同步和 FEAT_PAN 初始化 | [反汇编审计](instruction-audit.tsv) |
| Ubuntu 32 MiB 官方签名 HTTP 装包 | [max](ubuntu-http-32-max/summary.log) · [cortex-a72](ubuntu-http-32-cortex-a72/summary.log) |
| Ubuntu 64 MiB DNS、TLS 1.3 和官方签名装包 | [max](ubuntu-tls-64-max/summary.log) · [cortex-a72](ubuntu-tls-64-cortex-a72/summary.log) |
| Ubuntu 并发写入、签名装包、重启和 ext2 检查 | [512 MiB](ubuntu-stress-512/summary.log) · [1024 MiB](ubuntu-stress-1024/summary.log) |
| 极简版未剥离 ELF 和发行盘 ELF 检查 | [未剥离审计](pure-build-tests/arm64-elf-audit.tsv) · [发行盘](release-image/pure-linkage.tsv) |
| 极简版 8/16 MiB 启动、DNS、签名 HTTP、持久化和 ext2 检查 | [冷启动](pure-build-tests/arm64-summary.log) · [联网](pure-build-tests/arm64-network-summary.log) |
| 极简版 8 MiB TLS 1.3、错误证书和错误仓库签名 | [TLS 验收](pure-tls/summary.log) |
| 双盘离线 RTC、退出码 0/42、共享和 Ubuntu 数据盘及服务 | [双镜像功能](dual-ux/summary.log) |
| Ubuntu 转发端口、诊断、TTY 与历史，极简版 PTY 和 vi | [Ubuntu](ubuntu-console/summary.log) · [极简版](pure-pty/summary.log) |
| 发布盘 UID/GID、Ubuntu 兼容包和 ZIP 解压启动 | [盘内属主](release-image/ubuntu-ownership.log) · [ABI](release-image/ubuntu-protected-abi.tsv) · [解压实测](release-image/extracted-boot.log) |

Linux TCG 环境无法测量 Apple Silicon 原生 HVF 的冷启动时间。HVF 探测器的握手、超时和回退由 [启动器测试](launcher.log) 验证。公网镜像连接在宿主机上被拒绝，见 [宿主连接](public-tls-host.log) 和 [来宾连接](public-tls-guest.log)。签名装包使用本地保存的官方签名 Ubuntu 元数据，TLS 1.3 验收服务由测试脚本运行。SMP 的回退依据见 [架构说明](架构说明.md)。
