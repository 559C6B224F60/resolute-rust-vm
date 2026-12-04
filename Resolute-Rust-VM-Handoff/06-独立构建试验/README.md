# 可选的独立构建试验

此目录包含独立于固件主线的构建与内核试验。第一项适配宿主默认 umask 077。第二项把部分用户任务的内核栈分配失败传播为 ENOMEM。它们与第 01–04 轮固件原型独立。按需把补丁放进一份单独解压的 v0.7 源码。

在交接包根目录运行：

```sh
unzip Resolute-Rust-VM-0.7.zip -d candidate
patch -d candidate -p1 < "06-独立构建试验/patches/build-permissions.patch"
cp "06-独立构建试验/kernel/fallible-user-task.patch" candidate/kernel/
cp -R "06-独立构建试验/checks/." candidate/checks/
(cd candidate && sh rebuild.sh)
python3 candidate/checks/test-built-image.py candidate/rebuild-output \
  --dpkg "05-验收输入/dpkg_1.23.7ubuntu1_amd64.deb" \
  --hello-deb "05-验收输入/hello_2.10-5build1_amd64.deb"
sh candidate/checks/stack-allocation/test.sh "$PWD/candidate/rebuild-output"
```

宿主使用原版 README 所列的工具。验收及故障注入在独立写入层运行。故障注入验证的是指定探针的分配失败处理，64 MiB 真实联网更新仍需另测。此前的原始日志随附。

## 直接引导的内核架构检查

原有工具接受了把真实 x86-64 ELF 的机器类型改为 AArch64 的对照输入，并输出与原版相同的扁平镜像。修订后在打包前校验机器类型、ELF 类型、版本和程序头范围。用原盘的 ELF 重新制作直接启动内核后，字节与发布盘一致。可向解压的 v0.7 源码应用 `patch -d candidate -p1 < "06-独立构建试验/patches/direct-kernel-architecture.patch"`。本次交付的 v0.8 启动工具已包含该修订。整盘结构和离线软件包复核见[本次实测](evidence/v08-host-verification.txt)。
