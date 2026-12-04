# Rust dpkg-query 只读候选

该目录实现了 x86-64 上 `dpkg-query -W` 的第一段，只读取停机副本中的 dpkg 状态。入口接受 `--admindir`、`-W` 或 `--show`、默认显示格式 `${binary:Package}\t${Version}\n`、自定义字段组合 以及精确的包名或 `包名:架构`。同一包的多架构记录按名称和架构排序。显式请求可查看数据库中未安装的记录。支持原始路径字节及不参与输出的非 UTF-8 描述字段。

读取过程中发现编号的状态更新文件时退出 2，以免把未合并日志中的旧版本当成当前版本。字段宽度、其余字段、通配模式和触发器相关状态等超出这段实现的输入也会报告退出 2。候选目前独立构建，在兼容性通过前不进入 v0.7 根盘。发行版完整 dpkg-query 仍承担其余操作。候选基于 Rust 标准库，严格镜像还需使用具备完整 Rust 来源链的运行库。

格式化器可组合 `Package`、`binary:Package`、`Version` 与 `Architecture`。支持常用的换行、回车、制表、反斜杠与原始文本，含非 UTF-8 字节。多架构安装时，`Package` 返回纯包名，`binary:Package` 按照架构追加后缀。原版在第一个包名之后停止读取选项。新增的用例覆盖这一行为和生成完整三列清单的用法。

## 已取得的 Ubuntu 对照

用包内冻结的 dpkg_1.23.7ubuntu1_amd64.deb 解出原版查询 ELF，在 Linux x86-64 宿主的独立临时目录运行。30 项用例精确验证 stdout、stderr、退出码，覆盖已安装、保留配置、缺包、多架构、重复选择、非 UTF-8 路径、未安装，以及版本 epoch 格式。额外用例验证了缺失必填字段和待合并日志。日志中的新版本确实会改变原版结果。

`fixtures/v07.status` 从随包 v0.7 qcow2 的 GPT/ext2 根分区离线提取，原文件为 `/var/lib/dpkg/status`。SHA-256 为 `c9f3c87a4e4823e3f9f088236fa0e83a4e00ffc85935874cb4229fdabed44588`。Ubuntu 查询 ELF 提供的 88 行结果与随盘清单的包名、版本和已声明的架构后缀吻合。当前已实测 Ubuntu 对照，Rust 候选仍待编译和同组逐字节比较。

## 复跑

从交接包根目录验证 Ubuntu 对照：

~~~sh
python3 -B "08-dpkg查询/test_parity.py"
~~~

装有支持 Rust 2024 版的工具链时，编译候选并比较：

~~~sh
cargo build --manifest-path "08-dpkg查询/Cargo.toml" --locked --offline --release
python3 -B "08-dpkg查询/test_parity.py" \
  --candidate "08-dpkg查询/target/release/dpkg-query"
~~~
