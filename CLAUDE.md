# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 项目定位

AsrMtBench 是 **Windows 优先** 的本地 ASR/MT **文本评测**工具（Rust）。它只评测已有识别文本/译文，**不做**音频转写或机器翻译生成。同时提供：

- CLI：`asrmtbench`（crate `crates/bench-cli`）
- GUI：`asrmtbench-gui`（crate `crates/bench-gui`，egui/eframe）

二者共用同一套评测内核，禁止在 GUI/CLI 中重复实现指标。

权威产品/算法决策见 `docs/IMPLEMENTATION_PLAN.md`；用户操作见 `docs/USER_GUIDE.md`；COMETKiwi 状态见 `docs/COMETKIWI_VALIDATION.md`；发布验收见 `docs/RELEASE_ACCEPTANCE.md`。

## 常用命令

在仓库根目录执行（Windows / PowerShell）：

```powershell
# 编译 / 检查
cargo check --workspace
cargo build --workspace
cargo build --workspace --release --locked

# 测试
cargo test --workspace
cargo test -p bench-asr
cargo test -p bench-mt
cargo test -p bench-text
cargo test -p bench-io
cargo test -p bench-marian
# 跑单个测试（部分测试函数名为中文）
cargo test -p bench-asr 中文_cer
cargo test -p bench-mt zh_tokenizer

# 格式化
cargo fmt --all

# 本地运行 CLI
cargo run -p asrmtbench -- asr --reference samples/asr-reference.txt --hypothesis samples/asr-hypothesis.txt --language chinese --entities samples/entities.txt --output reports/asr-report.html
cargo run -p asrmtbench -- mt --source samples/mt-source.txt --reference samples/mt-reference.txt --hypothesis samples/mt-hypothesis.txt --metrics bleu,chrfpp --bleu-tokenizer zh --output reports/mt-report.json

# 本地运行 GUI
cargo run -p asrmtbench-gui

# 发布包（双击运行，生成 dist/AsrMtBench-<ver>-windows-x64.zip）
.\scripts\build-release.bat
```

发布脚本默认目标为 `x86_64-pc-windows-msvc`，使用 `--locked`，打入程序目录同层的 `marian.exe`、`marian-scorer.exe` 与 `libopenblas.dll`，不打入模型权重。

## Workspace 架构

```text
bench-gui ─┐
           ├──> 直接依赖 bench-asr / bench-mt / bench-io / bench-report / bench-core
bench-cli ─┘
                   bench-asr ──> bench-text ──> bench-core
                   bench-mt  ──> bench-marian ──> bench-core
                   bench-io  ──> bench-core
                   bench-report ──> bench-core
```

| Crate | 包名 | 职责 |
|---|---|---|
| `bench-core` | `bench-core` | 公共数据模型、配置、报告结构（无算法） |
| `bench-text` | `bench-text` | 正规化、ASR 切分（字/词/字素） |
| `bench-asr` | `bench-asr` | CER/WER、SER、Entity P/R/F1、Levenshtein 对齐、S/D/I 统计 |
| `bench-mt` | `bench-mt` | BLEU / chrF / chrF++，并编排 COMETKiwi |
| `bench-marian` | `bench-marian` | COMETKiwi Marian 子进程适配器（实验性） |
| `bench-io` | `bench-io` | 仅 TXT 导入（ASR 双文件 + 实体词典 + MT 动态 TXT） |
| `bench-report` | `bench-report` | HTML / JSON 导出 |
| `bench-cli` | **`asrmtbench`** | CLI 入口 |
| `bench-gui` | **`asrmtbench-gui`** | egui 工作台；Windows 下 `windows_subsystem = "windows"` |

依赖版本统一在根 `Cargo.toml` 的 `[workspace.dependencies]`；edition 为 **2024**。

### 关键路径

1. **IO**：`bench-io` 读入 `AsrSample` / `MtSample`
2. **评测**：`bench_asr::evaluate_samples` 或 `bench_mt::evaluate_samples`
3. **报告**：`bench-report` 写出 `EvaluationReport` / `MtEvaluationReport`（`schema_version = "2"`）

改指标定义、输入字段语义或报告 schema 前，先更新 `docs/IMPLEMENTATION_PLAN.md`。

## 关键约束（不要随意改）

### ASR

- 中文 CER 按 **Unicode 字符**（`.chars()`），禁止按字节 `.len()`/`.bytes()` 计数。
- 英文 WER 按 Unicode 空白分词。
- 产品面用 **语言**（中文/英文）选择单位，不暴露字符/单词/字素三选一。
- 语料级 SER：句 `error_rate > 0` 或 `None` 计错；`SER = 错误句数 / 总句数`。
- Entity：可选全局词典，整库计数；中文子串 / 英文整词；输出 P/R/F1。
- 错误率：`(S + D + I) / N`，允许 >100%；参考为空且 hyp 非空时 `error_rate = null`（不用 infinity）。
- 语料级用 **微平均** `sum(S+D+I)/sum(N)`。
- 对齐回溯固定优先级：`正确 > 替换 > 删除 > 插入`（有单测锁定）。
- DP 有 `alignment.max_cells` 上限，超限返回错误，不得崩溃。

### MT

- BLEU 兼容 SacreBLEU 语义；tokenizer：`none` / `13a` / `zh`；平滑：`none` / `exp` / `floor`。
- 报告中保留 `compatibility` 字段（默认 `sacrebleu-2.x-compatible`）。
- BLEU/chrF++ 输出 0–100；COMETKiwi 输出 0–1。产品面不暴露 chrF（仅 chrF++）。
- BLEU **不要**先套 ASR 正规化再分词。

### COMETKiwi（实验性）

- 模型：`Unbabel/wmt22-cometkiwi-da-marian`，许可 **CC BY-NC-SA 4.0**，使用前必须用户确认（CLI：`--accept-cometkiwi-license`）。
- 输入 `source` + `hypothesis`，无 `reference`；经程序目录下的 `marian.exe evaluate` 推理。
- **阶段 5 权威分数比对未完成**，不得当作正式默认能力；不自动下载模型、不读 HF token、不把权重提交仓库或打进发布包。
- 配置模板：`config.example.toml`。

### 输入格式

- ASR：UTF-8 TXT 双文件（行对齐）+ 可选 `entities.txt`（一行一词）。
- MT：UTF-8 TXT；BLEU/chrF 需要 reference；COMETKiwi 需要 source；hypothesis 必填。
- 不再支持 CSV/JSONL 输入与 CSV 导出。

## GUI 注意点

- 浅色靛蓝主题；左配置约 30%，右结果区五卡（CER/WER、SER、Entity、总字/词数、总句数）。
- 输出只选文件夹，默认 `reports/`，自动生成 HTML。
- 后台线程跑评测；支持取消。
- Windows 启动时加载系统中文字体（微软雅黑/黑体/宋体等）。
- GUI 子系统下不应弹出额外控制台窗口。

## 测试与样例

- 单元测试分布在各库 `src/lib.rs` 的 `#[cfg(test)]` 模块（无顶层 `tests/` 集成目录）。
- 样例数据：`samples/asr-reference.txt`、`samples/asr-hypothesis.txt`、`samples/entities.txt`、`samples/mt-*.txt`。
- 修改对齐优先级、tokenizer、平滑、正规化默认值、SER/Entity 规则，必须补/改对应单测。

## 文档索引

| 文档 | 用途 |
|---|---|
| `docs/IMPLEMENTATION_PLAN.md` | 产品范围、模块边界、算法规则、验收标准（改行为先改它） |
| `docs/USER_GUIDE.md` | CLI/GUI 使用说明 |
| `docs/COMETKIWI_VALIDATION.md` | COMETKiwi 未完成验证清单 |
| `docs/RELEASE_ACCEPTANCE.md` | 发布验收状态与实机检查项 |
| `licenses/THIRD_PARTY.md` | 第三方与模型许可说明 |
| `scripts/build-release.bat` | Windows x64 发布打包 |
