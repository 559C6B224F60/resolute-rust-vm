# x86-64 使用指南

在 macOS（QEMU TCG）或 Linux（KVM / TCG）上运行两套 x86-64 镜像。

## 1. 启动与性能档位

```sh
./resolute ubuntu-x86_64         # 默认 32 MiB / 1 vCPU，Ubuntu 26.04 兼容版
./resolute pure-x86_64           # 默认 16 MiB / 1 vCPU，100% 纯 Rust 零 libc 极简版

# 性能档位与极限低内存
VM_PROFILE=dev ./resolute ubuntu-x86_64      # 256 MiB / 2 vCPU
VM_PROFILE=heavy ./resolute ubuntu-x86_64    # 512 MiB / 4 vCPU
VM_RAM=1024 VM_SMP=4 ./resolute ubuntu-x86_64
VM_RAM=12 VM_NET=off ./resolute pure-x86_64  # 12 MiB Rust BIOS 离线启动
VM_RAM=32 VM_NET=nat ./resolute pure-x86_64  # 32 MiB 启用 NAT + TLS 1.3
```

> **提示**：Linux 宿主若支持 KVM，可传 `VM_ACCEL=kvm` 获得接近原生速度；默认开启 `-rtc base=utc` 离线时间同步。来宾输入 `exit` 自动同步磁盘并关机，加 `VM_SNAPSHOT=1` 可在退出时丢弃磁盘改动。

## 2. 宿主机互通与命令模式

```sh
# 1. 一键沙箱命令执行（透传来宾真实退出码）
./resolute ubuntu-x86_64 --run 'date -u; exit 42'
printf 'exit=%s\n' "$?"

# 2. 宿主机工作区桥接
VM_SHARE="$PWD/workspace" VM_RAM=32 ./resolute pure-x86_64
# 来宾内执行：vm-share ls | vm-share pull src /root/src | vm-share push /root/src out | vm-share sync /workspace

# 3. 端口映射
VM_PORT=8080:8080 ./resolute ubuntu-x86_64
```

## 3. Ubuntu 兼容版运维

```sh
apt update
apt install -y jq tree hello
apt list --installed
dpkg --configure -a  # 安装中断后自愈
vm-doctor            # 系统信息、RTC 与网络检查
vm-top               # 进程状态快照
tty-resize           # 按需同步终端尺寸（或 tty-resize 40 120）
```

- **持久化数据盘（`/data`）**：
  ```sh
  qemu-img create -f raw data.raw 256M
  VM_DATA_DISK="$PWD/data.raw" VM_INIT_DATA_DISK=1 ./resolute ubuntu-x86_64
  ```
- **后台服务管理（`vm-service`）**：将 `command=/usr/local/bin/my-daemon` 写入 `/etc/resolute/services.d/demo.conf`，通过 `vm-service start|stop|restart|status|enable|logs demo` 管理（日志位于 `/run/log/demo.log`）。

## 4. 纯 Rust 极简版终端与工具

- **交互控制台**：支持方向键、Home/End、Tab 路径与命令补全、`/root/.history` 持久化历史、`Ctrl+C` / `Ctrl+L` / `Ctrl+W`。
- **内置全屏 `vi`**：支持 `i/a/o`、`x/dd`、`/pattern` 与 `:w`/`:q`/`:wq`/`:q!`。
- **零 libc `fetch` / `wget`**：支持 `fetch -I https://example.org/`、`fetch --retry 2 -o /tmp/page.html https://example.org/` 及 `--sha256 HEX` 校验。
