# ARM64（Apple Silicon）使用指南

在 Apple Silicon Mac 或 ARM64 Linux 主机上使用 QEMU 10+ 与 Python 3 运行两套 ARM64 镜像。

## 1. 启动与性能档位

```sh
# Apple Silicon Mac（自动探测 HVF，失败时回退 TCG）
./resolute ubuntu-arm64          # 默认 64 MiB，Ubuntu 26.04 兼容版
./resolute pure-arm64            # 默认 8 MiB，100% 纯 Rust 零 libc 极简版

# 显式指定加速器或内存档位
VM_ACCEL=hvf ./resolute ubuntu-arm64
VM_PROFILE=dev ./resolute ubuntu-arm64     # 256 MiB
VM_PROFILE=heavy ./resolute ubuntu-arm64   # 512 MiB
VM_RAM=1024 ./resolute ubuntu-arm64        # 自定义 1024 MiB
VM_SNAPSHOT=1 ./resolute ubuntu-arm64      # 临时只读快照，退出丢弃磁盘改动
```

> **说明**：在来宾输入 `exit` 会自动 `sync` 磁盘并优雅关机。Asterinas 0.19.0 AArch64 当前仅支持 1 vCPU；传入更高的 `VM_SMP` 时启动器会友好提示并继续以 1 vCPU 启动。

## 2. 宿主机与来宾互通

```sh
# 1. 一键沙箱命令执行（透传真实退出码）
VM_NET=off ./resolute pure-arm64 --run 'date +%Y'
VM_RUN='exit 42' ./resolute ubuntu-arm64; echo $?

# 2. 宿主机目录桥（回环监听 + 会话随机 Token，不写入 Shell 历史）
VM_SHARE="$PWD/workspace" ./resolute ubuntu-arm64
# 来宾内执行：
vm-share ls
vm-share pull host-dir /workspace
vm-share push /workspace host-output
vm-share sync /workspace

# 3. 端口映射（宿主机 127.0.0.1:8080 -> 来宾 8080）
VM_PORT=8080:8080 ./resolute ubuntu-arm64
```

## 3. Ubuntu 兼容版运维

```sh
apt update
apt install -y jq tree hello
apt list --installed
apt recover          # 等价于 dpkg --configure -a
vm-doctor            # 系统健康与网络/时钟快照
vm-top               # 进程状态快照
tty-resize           # 按需同步宿主机终端行列（也可 tty-resize 40 120）
```

- **持久化数据盘（`/data`）**：
  ```sh
  qemu-img create -f raw data.ext2 128M
  VM_DATA_DISK="$PWD/data.ext2" VM_INIT_DATA_DISK=1 ./resolute ubuntu-arm64
  ```
  首次加 `VM_INIT_DATA_DISK=1` 自动格式化全零盘并挂载到 `/data`；后续只需传 `VM_DATA_DISK="$PWD/data.ext2"`。
- **后台服务管理（`vm-service`）**：将服务启动脚本写入 `/etc/resolute/services.d/<名称>`（末尾用 `exec` 运行前台进程），即可使用 `vm-service start|stop|restart|status|enable|logs <名称>` 管理，关机前自动优雅停止。

## 4. 极简版终端与 TLS 1.3

- **行编辑与补全**：支持方向键光标移动与 `/root/.history` 历史翻阅、Tab 补全路径与命令、`Ctrl+C` 清空当前行、`Ctrl+L` 清屏、`Ctrl+W` 删词。
- **全屏编辑器**：`vi <文件>` 支持 `i/a/o` 插入、`Esc` 返回命令模式、`x/dd` 删除、`/pattern` 搜索、`:wq` 保存退出、`:q!` 放弃修改。
- **零 libc HTTPS**：`fetch <URL> <输出路径> [SHA256:HEX]` 默认内置 WebPKI 根证书，支持 TLS 1.3。
