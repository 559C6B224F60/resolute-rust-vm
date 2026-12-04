# Resolute Rust VM v3.0 ARM64 使用指南

## 启动

在 Apple Silicon Mac 上安装 QEMU 10 或更新版本，以及 Python 3。下载发行包及其 `.sha256` 文件，在解压前执行 `shasum -a 256 -c Resolute-Rust-VM-v3.0-arm64.zip.sha256`。解压后进入解压目录，校验镜像和启动脚本。

```sh
brew install qemu
shasum -a 256 -c SHA256SUMS-arm64
sh ./start-macos-arm64-ubuntu.sh
sh ./start-macos-arm64.sh
```

Ubuntu 版默认 64 MiB，保留 Ubuntu ARM64 的 glibc、PAM 与 Perl 基础包。极简版默认 8 MiB，使用独立的纯 Rust 微内核和静态零 libc 用户态。两版的默认提示符均为 `resolute# `。在来宾输入 `exit` 会同步磁盘并关机。

Apple Silicon 默认先探测 HVF，启动参数为 `-accel hvf -cpu host`。可用 `VM_ACCEL=hvf` 直接启动，用 `VM_ACCEL=tcg` 强制模拟。Ubuntu TCG 默认 `cortex-a72`，可用 `VM_CPU=max` 验证 FEAT_PAN 路径。Ubuntu 的 `VM_PROFILE=dev` 和 `heavy` 分别使用 256 MiB 和 512 MiB，也可直接指定 `VM_RAM=1024`。两版使用 1 vCPU，指定更高的 `VM_SMP` 会得到提示并继续启动。

## 宿主机与来宾互通

```sh
VM_NET=off sh ./start-macos-arm64.sh --run 'date +%Y'
VM_RUN='exit 42' sh ./start-macos-arm64-ubuntu.sh
VM_SHARE="$PWD/shared" sh ./start-macos-arm64-ubuntu.sh
VM_PORT=8080:8080 sh ./start-macos-arm64-ubuntu.sh
```

`--run` 接收一条 Shell 命令行。它在来宾关机后返回该命令的退出码，默认运行超时为 300 秒，可用 `VM_RUN_TIMEOUT` 调整。使用 `VM_SNAPSHOT=1` 可让本次虚拟磁盘写入随退出丢弃。

两版均可用 `VM_SHARE`。启动前创建共享目录，来宾内执行：

```sh
vm-share ls
vm-share pull host-directory /workspace
vm-share push /workspace host-output
vm-share sync /workspace
```

桥接进程仅监听宿主机回环地址，来宾经 NAT 使用会话令牌。文件逐块传输并校验 SHA-256，保留普通权限位。同步会交换两边缺少的文件，遇到同名且内容不同的文件时报错，可用显式的 `pull` 或 `push` 选择覆盖方向。启动器注入的连接令牌不写入 Shell 历史。端口转发将宿主机 `127.0.0.1:8080` 连接到 Ubuntu 来宾对应 TCP 端口。来宾服务监听 NAT 地址 `10.0.2.15`。

## Ubuntu 运维

```sh
apt update
apt install -y jq tree hello
apt list --installed
apt recover
vm-doctor
vm-top
tty-resize 32 100
```

`apt recover` 调用 `dpkg --configure -a`。Ubuntu 交互命令写入 `/root/.sh_history`。可在 `/etc/resolute/services.d/名称` 保存服务启动脚本，脚本最后用 `exec` 运行前台进程。用 `vm-service start|stop|restart|status|enable|logs 名称` 管理。日志位于 `/var/log/resolute`，启用的服务会在下次启动时运行，并在关机前停止。

用 `VM_DATA_DISK` 挂载已有的 ext2 数据盘。对于新建的全零盘，可在首次启动时加上 `VM_INIT_DATA_DISK=1`：

```sh
qemu-img create -f raw data.ext2 128M
VM_DATA_DISK="$PWD/data.ext2" VM_INIT_DATA_DISK=1 sh ./start-macos-arm64-ubuntu.sh
```

数据盘挂载到 `/data`。以 `VM_DATA_DISK="$PWD/data.ext2"` 重新启动即可访问保存的数据。

## 极简版

方向键编辑当前行和查阅 `/root/.history`，Tab 补全路径或命令。`Ctrl+C` 清掉当前输入，`Ctrl+L` 清屏，`Ctrl+W` 删除光标前的一个词。`vi FILE` 中按 `i` 插入，`Esc` 回到命令模式，`:wq` 保存退出，`:q!` 放弃修改。

`fetch URL OUTPUT [SHA256:HEX]` 支持 TLS 1.3。默认使用内置 WebPKI 根，显式安装 `/etc/ssl/certs/ca-certificates.crt` 后使用该信任库。极简版的签名仓库应提供符合微内核 ABI 的 AArch64 零 libc 软件包。

## 复验

源码位于 `ux-arm64`。Linux TCG 使用 `复验/arm64/audit_kernel.py`、`复验/arm64/verify_ubuntu.py` 和 `Resolute-Rust-VM-Handoff/15-生产级可用性-arm64/verify_ux_arm64.py`。测试前清除宿主代理变量。

```sh
unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY
python3 复验/arm64/verify_launcher.py
python3 Resolute-Rust-VM-Handoff/15-生产级可用性-arm64/verify_ux_arm64.py \
  --pure /path/to/resolute-pure-rust-arm64 --ubuntu /path/to/resolute-ubuntu-arm64
```

Apple Silicon 上可分别用 `VM_ACCEL=hvf` 运行两个启动器，记录从 QEMU 开始到首个 `resolute# ` 的时间。发行证据记录实际运行的环境、镜像及测量结果。
