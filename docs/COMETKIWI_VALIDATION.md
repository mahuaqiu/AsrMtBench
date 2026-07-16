# COMETKiwi 验证状态

## 当前结论

截至 2026-07-14，`bench-marian` 已完成实验性 Marian 适配器和本地协议校验，但阶段 5 的正式技术验证尚未完成。仓库中没有提交模型权重或官方固定样例，因此不能声称已经完成官方分数比对，也不能把 COMETKiwi 作为正式版默认能力启用。

当前实现会明确记录以下状态：

- 模型名称为 `Unbabel/wmt22-cometkiwi-da-marian`。
- 模型许可证为 `CC BY-NC-SA 4.0`，CLI 和 GUI 都要求用户主动确认许可。
- 报告记录模型文件清单和 SHA-256 汇总哈希。
- 运行时使用 `marian.exe evaluate`，适配器生成临时 source/hypothesis 文本文件并解析逐行分数；发布包同时携带 `marian-scorer.exe`。
- 适配器固定检查程序目录下的模型目录、模型权重、`vocab.spm`、`marian.exe` 和 OpenBLAS 动态库，并检查输出条数和 0 到 1 的有限分数。
- 官方实现分数对比尚未通过前，功能标记为实验性，不提供未经验证的综合总分。

## 外部验证清单

取得已授权的模型文件并将其放入程序目录下的 `wmt22-cometkiwi-da-marian` 后，按以下顺序执行：

1. 记录模型仓库 revision、所有文件大小和 SHA-256。
2. 确认运行时版本、词表、SentencePiece 文件和特殊 token 规则。
3. 用固定样例分别运行单条和批量输入，确认输入输出顺序一致。
4. 与官方 `wmt22-cometkiwi-da` 实现逐句比对分数，并记录误差阈值和环境。
5. 测量 Windows CPU 启动时间、批量吞吐、峰值内存和超时行为。
6. 核对运行时及其动态库的分发许可证。
7. 将模型 revision、文件哈希、运行时版本和验证时间写入发布验收记录。

示例命令：

```powershell
cargo test -p bench-marian
cargo run -p asrmtbench -- mt --source samples/mt-source.txt --hypothesis samples/mt-hypothesis.txt --metrics cometkiwi --accept-cometkiwi-license --output cometkiwi.json
```

在上述外部条件满足并完成固定样例比对前，不应把阶段 5 标记为验收完成；阶段 6 仅表示实验性接入、错误处理和报告字段已经具备。
