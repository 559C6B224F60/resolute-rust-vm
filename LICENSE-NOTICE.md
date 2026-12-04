# License & Component Notice

本仓库由多类组件共同构成，各部分的许可条款如下：

1. **本项目原创源码与脚本**（`resolute`、`scripts/`、`os/01–10`、`os/12–15` 自研 Rust 工具链、测试套件与文档）：默认按 **MIT License** 提供（参见对应子项目源码头部 `SPDX-License-Identifier: MIT`）。
2. **Asterinas 内核与配套组件**（`os/11-*`、`os/13-*/asterinas/` 所构建与打补丁的内核）：遵循上游 **Mozilla Public License 2.0 (MPL-2.0)**。
3. **Ubuntu Base 26.04 LTS 兼容盘用户态文件**（仅存在于 `resolute-ubuntu-x86_64` 与 `resolute-ubuntu-arm64` 发行镜像中）：遵循 Canonical / Ubuntu 上游各软件包各自声明的开源许可证（GPL、LGPL、MIT、BSD、Apache-2.0 等）。

本仓库为个人实验与工程研究项目；使用或再分发发行镜像时请同时遵守上述各上游组件的许可要求。
