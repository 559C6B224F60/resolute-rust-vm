# 从源码重建

日常使用无需自行编译，直接运行 `./resolute` 即可自动下载官方校验过的 v3.0.0 发行镜像。如需审计或修改内核与系统组件后从源码重建，请按以下步骤操作。

## 1. 构建环境

- 工具链：`Rust nightly-2026-07-21`（LLVM `22.1.8`）
- Docker 构建镜像：`os/11-深层内核与超轻量x86/builder/Dockerfile`（构建为 `resolute-builder:m05`）

```sh
docker build -t resolute-builder:m05 -f os/11-深层内核与超轻量x86/builder/Dockerfile os/11-深层内核与超轻量x86/builder
```

## 2. 恢复大型上游构建底包

Git 仓库中已剔除大型压缩归档。重建前先运行底包恢复脚本，并从 Release [`m4-integrated-2026-12-03`](https://github.com/559C6B224F60/resolute-rust-vm/releases/tag/m4-integrated-2026-12-03) 取出 `复验/ubuntu-base-26.04-base-{amd64,arm64}.tar.gz` 放入 `tests/suites/`：

```sh
sh ./scripts/fetch-build-inputs.sh
```

## 3. 四套镜像构建入口

在 `resolute-builder:m05` 容器内执行：

```sh
# 1. x86-64 Ubuntu 兼容版 + v3.0 UX 增强
export RESOLUTE_UBUNTU_BASE="$PWD/tests/suites/ubuntu-base-26.04-base-amd64.tar.gz"
bash os/14-Rust核心系统重写/build_v20.sh "$PWD/out/ubuntu-x86_64"
bash os/15-生产级可用性-x86_64/build_ubuntu.sh "$PWD/out/ubuntu-x86_64"

# 2. x86-64 零 libc 极简版
bash os/12-Rust包管理与用户态/build_pure_rust_vm.sh "$PWD/out/pure-x86_64"

# 3. ARM64 零 libc 极简版（含 TLS 1.3、vi、行编辑、vm-share）
bash os/13-ARM64内核与EL0用户态/build_and_verify.sh "$PWD/out/pure-arm64"

# 4. ARM64 Ubuntu 兼容版（Asterinas ARM64 + FEAT_PAN + HVF MMIO 修复 + UX 增强）
export RESOLUTE_UBUNTU_BASE_ARM64="$PWD/tests/suites/ubuntu-base-26.04-base-arm64.tar.gz"
RESOLUTE_ARM64_MICRO_BUILD="$PWD/out/pure-arm64" \
  bash os/13-ARM64内核与EL0用户态/asterinas/build_ubuntu.sh "$PWD/out/ubuntu-arm64"
bash os/15-生产级可用性-arm64/stage-ubuntu.sh "$PWD/out/ubuntu-arm64"
```
