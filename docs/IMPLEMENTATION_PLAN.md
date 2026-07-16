# AsrMtBench 详细设计与实施计划

## 1. 文档目的

本文档用于指导 AsrMtBench 的后续设计、开发、测试和发布。项目目标是实现一个基于 Rust 的本地 ASR/MT 评测工具，同时提供 GUI 和 CLI，支持批量输入、指标计算、错误对齐展示和易于理解的离线报告。

本文档记录当前已经确定的产品范围、技术方案、模块边界、数据格式、算法规则、验收标准和风险控制。后续开发如需改变指标定义、模型或输出格式，应先更新本文档，再修改代码。
## 当前实施状态（2026-07-15）

- 阶段 0～2：已完成并提交，包含 Workspace、ASR 核心、CLI、JSON/HTML 报告。
- 阶段 3：已完成并提交，包含 BLEU、`none`/`13a`/`zh` tokenizer、平滑、chrF/chrF++、MT CLI 和报告。
- 阶段 4：已完成并提交，包含 GUI 工作台、后台运行、取消、结果详情和报告导出。
- 阶段 5：未完成正式验收。`bench-marian` 已提供实验性适配器、本地协议校验和验证说明，但尚无模型权重及官方固定样例，未完成权威分数比对；Windows 发布包会携带 Marian 运行时文件。
- 阶段 6：已完成实验性产品接入范围，包含 CLI/GUI 配置、许可证确认、模型清单哈希、批量协议、超时和错误诊断；在阶段 5 通过前不作为正式 COMETKiwi 能力启用。
- 阶段 7：已完成发布脚本、Windows x64 Release 构建流程、ZIP 内容模板、用户手册、示例数据和许可证清单；干净 Windows 10/11 实机验收仍需在目标环境执行。
- **2026-07-15 GUI/ASR 收紧重写**：语言驱动 CER/WER、SER、Entity P/R/F1；输入仅 TXT；输出 HTML/JSON；GUI 浅色靛蓝工作台；报告 schema v2。权威细节见 `docs/superpowers/specs/2026-07-15-asrmtbench-gui-asr-redesign-design.md`。

阶段 5 的未完成项和阶段 7 的外部验收项不会被标记为已完成，详见 `docs/COMETKIWI_VALIDATION.md` 和 `docs/RELEASE_ACCEPTANCE.md`。

## 2. 已确定的产品决策

### 2.1 总体要求

- 主程序使用 Rust 开发。
- Windows 平台优先，最终提供可运行的 EXE。
- 同时提供 GUI 和 CLI，二者共用同一套评测内核。
- 支持文件批量评测（UTF-8 TXT）。
- 支持导出 HTML 和 JSON 报告（不再提供 CSV）。
- HTML 报告重点展示总览（含总字/词数、总句数）、整段只标错对照。
- 核心字面指标离线运行，不依赖 Python。
- 神经模型作为独立模型包，不嵌入主 EXE。

### 2.2 ASR 指标

- 中文：字错率 CER（Unicode 字符）；英文：词错率 WER（空白分词）。
- 界面用 **语言** 选择，不暴露字符/单词/字素。
- 新增语料级 **SER**（句错率，定义 B）。
- 新增可选 **Entity P/R/F1**（全局词典，整库计数）。
- 输出正确、替换、删除、插入四类编辑操作。
- GUI 和 HTML 只标错误（替换红、漏识橙删除线、多识蓝下划线）。

### 2.3 MT 指标

- 实现 SacreBLEU 兼容的 BLEU。
- 中文 BLEU 支持 `zh` tokenizer。
- 英文及常见空格语言支持 `13a` tokenizer。
- 实现 chrF 和 chrF++。
- 语义指标只考虑 `Unbabel/wmt22-cometkiwi-da-marian`。
- 不集成 MetricX-24-Hybrid。

### 2.4 COMETKiwi 已知约束

- 模型用途为无参考 MT 质量评估。
- 输入为源文 `source` 和待评译文 `hypothesis`。
- 模型不要求标准译文 `reference`。
- 模型输出为 0 到 1 的分数，越高通常表示翻译质量越好。
- 模型是微软团队转换的 Marian 版本，不能在未验证前假定为 ONNX 模型。
- Hugging Face 仓库需要登录并接受许可条件后才能访问模型文件。
- 模型许可证为 CC BY-NC-SA 4.0，存在非商业用途限制。
- 模型卡当前没有完整的实际推理示例，集成前必须完成兼容性验证。

## 3. 范围定义

### 3.1 首个正式版本范围

首个正式版本应包含：

- 中文 CER 和英文 WER。
- ASR 编辑距离、完整编辑路径及 S/D/I 统计。
- ASR 单条输入和批量文件输入。
- BLEU 的 `zh`、`13a` 和 `none` tokenizer。
- chrF 和 chrF++。
- COMETKiwi Marian 模型适配器，但仅在模型兼容性验证通过后启用。
- GUI 工作台。
- CLI 子命令。
- TXT、CSV 和 JSONL 输入。
- HTML、JSON 和 CSV 输出。
- Windows x64 发布包。

### 3.2 暂不包含

- MetricX-24-Hybrid。
- 云端账号和在线任务管理。
- 音频转写功能。本工具评测已有的识别文本，不执行 ASR 推理。
- 机器翻译生成功能。本工具评测已有的翻译结果，不执行翻译。
- 多用户协作和数据库服务。
- 未经验证的综合总分。
- 首版 macOS 和 Linux 安装包。

### 3.3 可选后续功能

- XLSX 输入和结果导出。
- 更多 SacreBLEU tokenizer。
- ASR 时间戳和音频片段关联。
- 自定义术语表和归一化词典。
- 任务历史记录。
- 多个模型后端和 GPU 推理。
- 超大数据集的流式评测和分页报告。

## 4. 用户与典型使用场景

### 4.1 ASR 单条检查

用户在 GUI 中粘贴标准文本和 ASR 识别文本，选择 CER 或 WER，立即获得分数、错误数量和逐字/逐词对齐结果。

### 4.2 ASR 批量评测

用户导入包含 `id`、`reference`、`hypothesis` 的 CSV 或 JSONL 文件。程序计算语料级 CER/WER、逐句分数、最差样本和高频识别错误，并导出 HTML 报告。

### 4.3 MT 有参考评测

用户导入标准译文和待评译文。中文使用 BLEU `zh` 和 chrF++，英文使用 BLEU `13a` 和 chrF++。程序显示语料级指标及逐句诊断分数。

### 4.4 MT 无参考语义评测

用户导入源文和待评译文，并配置已授权下载的 COMETKiwi Marian 模型。程序批量调用模型，输出逐句语义质量分和语料平均分。

### 4.5 命令行自动化

用户通过 CLI 在脚本或 CI 中执行批量评测，读取 JSON 输出，并根据阈值决定任务是否通过。

## 5. 总体架构

项目采用 Cargo Workspace。GUI 和 CLI 只负责交互和任务编排，不重复实现指标。

```text
AsrMtBench/
├── Cargo.toml
├── crates/
│   ├── bench-core/       # 公共数据模型、配置、任务接口
│   ├── bench-text/       # 文本正规化、切分、语言辅助判断
│   ├── bench-asr/        # WER、CER、对齐和错误统计
│   ├── bench-mt/         # BLEU、chrF、MT 指标统一接口
│   ├── bench-marian/     # COMETKiwi Marian 运行时适配器
│   ├── bench-io/         # TXT、CSV、JSONL 输入输出
│   ├── bench-report/     # HTML、JSON、CSV 报告
│   ├── bench-cli/        # CLI 程序
│   └── bench-gui/        # egui 桌面程序
├── docs/
├── tests/
│   ├── fixtures/         # 固定输入样例
│   ├── golden/           # 权威实现的黄金结果
│   └── compatibility/    # 模型和指标兼容性测试说明
├── models/               # 本地模型目录，不提交模型权重
├── runtimes/             # 可选 Marian 运行时
└── licenses/             # 第三方许可证
```

### 5.1 依赖方向

```text
bench-gui ─┐
           ├──> bench-core ──> bench-asr ──> bench-text
bench-cli ─┘       │
                   ├──> bench-mt ────────> bench-text
                   ├──> bench-marian
                   ├──> bench-io
                   └──> bench-report
```

禁止 GUI 直接调用底层算法内部函数。GUI 和 CLI 都通过 `bench-core` 暴露的任务接口运行评测，确保参数、结果和错误处理一致。

## 6. 技术选型

| 领域 | 建议组件 | 用途 |
|---|---|---|
| Workspace | Cargo Workspace | 多 crate 管理 |
| GUI | `egui`、`eframe` | Windows 桌面工作台 |
| CLI | `clap` | 子命令和参数解析 |
| 序列化 | `serde`、`serde_json` | 配置和 JSON 报告 |
| CSV | `csv` | CSV 导入和导出 |
| Unicode | `unicode-normalization` | NFC/NFKC 正规化 |
| 字素切分 | `unicode-segmentation` | 可见字素高级模式 |
| 并行计算 | `rayon` | 纯 CPU 指标批处理 |
| 异步/任务 | 标准线程或 `tokio` | GUI 后台任务与子进程管理 |
| 错误定义 | `thiserror` | 库错误类型 |
| 应用错误 | `anyhow` | CLI/GUI 顶层错误上下文 |
| 日志 | `tracing` | 运行日志和诊断 |
| 文件对话框 | `rfd` | GUI 文件选择 |
| HTML | 模板引擎或类型安全渲染 | 单文件报告生成 |
| 哈希 | `sha2` | 模型文件和配置校验 |

具体 crate 版本应在初始化开发环境时选择稳定版本并锁定到 `Cargo.lock`。引入依赖前需检查许可证。

## 7. 核心数据模型

### 7.1 输入样本

```rust
pub struct AsrSample {
    pub id: String,
    pub reference: String,
    pub hypothesis: String,
    pub metadata: BTreeMap<String, String>,
}

pub struct MtSample {
    pub id: String,
    pub source: Option<String>,
    pub reference: Option<String>,
    pub hypothesis: String,
    pub metadata: BTreeMap<String, String>,
}
```

字段规则：

- `id` 必须在单次任务中唯一；没有 ID 时由导入器按行号生成。
- `reference` 在 ASR 中表示标准文本。
- `hypothesis` 表示 ASR 识别结果或 MT 待评译文。
- MT 的 `source` 用于 COMETKiwi。
- MT 的 `reference` 用于 BLEU 和 chrF。
- 导入器不得静默丢弃额外字段，应保存在 `metadata` 中。

### 7.2 ASR 配置

```rust
pub enum AsrUnit {
    Word,
    Character,
    Grapheme,
}

pub struct AsrEvaluationConfig {
    pub unit: AsrUnit,
    pub normalization: NormalizationConfig,
    pub alignment: AlignmentConfig,
}
```

### 7.3 MT 配置

```rust
pub enum BleuTokenizer {
    Zh,
    ThirteenA,
    None,
}

pub struct MtEvaluationConfig {
    pub bleu: Option<BleuConfig>,
    pub chrf: Option<ChrfConfig>,
    pub cometkiwi: Option<CometKiwiConfig>,
    pub normalization: NormalizationConfig,
}
```

### 7.4 对齐操作

```rust
pub enum EditOperation<T> {
    Correct { reference: T, hypothesis: T },
    Substitute { reference: T, hypothesis: T },
    Delete { reference: T },
    Insert { hypothesis: T },
}
```

### 7.5 任务结果

```rust
pub struct EvaluationReport {
    pub schema_version: String,
    pub run: RunMetadata,
    pub config: EvaluationConfigSnapshot,
    pub summary: EvaluationSummary,
    pub samples: Vec<SampleResult>,
    pub diagnostics: Vec<Diagnostic>,
}
```

报告必须包含 Schema 版本，以便后续兼容旧报告。报告中的配置应为任务开始时的不可变快照。

## 8. 文本正规化与 Unicode 切分

### 8.1 设计原则

- 原始文本必须保留。
- 正规化文本必须可在结果中查看。
- 所有正规化步骤均可追踪并写入报告。
- ASR 和 MT 不得无条件共用同一套正规化默认值。
- 不允许使用 `.len()` 或 `.bytes()` 作为中文 CER 的计数单位。

### 8.2 正规化配置

建议支持：

- Unicode：关闭、NFC、NFKC。
- 英文大小写：保留或统一小写。
- 连续空白：保留或合并。
- 首尾空白：保留或移除。
- 标点：保留、全部移除或按自定义集合移除。
- ASR CER 空格：保留或忽略。
- 自定义替换规则：按配置文件顺序执行。

第一版默认值：

| 场景 | Unicode | 大小写 | 标点 | 空格 |
|---|---|---|---|---|
| 中文 CER | NFC | 保留 | 保留 | 忽略 |
| 英文 WER | NFC | 转小写 | 保留 | 合并后分词 |
| BLEU | 按 tokenizer 规则 | 默认保留 | 按 tokenizer 规则 | 按 tokenizer 规则 |
| chrF | NFC | 默认保留 | 保留 | 默认忽略 |

BLEU 的 tokenizer 行为必须与 SacreBLEU 兼容，不能先套用 ASR 正规化再分词。

### 8.3 切分方式

#### 中文 CER

默认使用 `.chars()`，以 Unicode 标量值为单位。该方式与常见 CER 工具更容易对齐。

```text
我爱代码 -> 我 / 爱 / 代 / 码
```

#### 英文 WER

默认使用 `.split_whitespace()`，以 Unicode 空白分隔词。

```text
I love Rust -> I / love / Rust
```

#### 可见字素模式

使用 `unicode-segmentation` 的字素簇切分，用于组合音标、emoji 和复杂书写系统。该模式属于高级选项，不作为中文 CER 默认值。

### 8.4 自动模式

GUI 可以根据文本特征推荐 CER 或 WER，但不得静默改变用户选择。自动模式应显示最终采用的单位，并写入报告。第一版 CLI 默认要求显式指定 `--unit char` 或 `--unit word`，避免自动判断造成结果不可复现。

## 9. ASR 算法设计

### 9.1 指标定义

设标准文本单位数为 `N`：

```text
错误数 = S + D + I
WER/CER = (S + D + I) / N
```

- `S`：替换。
- `D`：删除，即标准文本存在而识别结果缺失。
- `I`：插入，即识别结果包含额外内容。
- `C`：正确匹配。

WER/CER 允许超过 100%，不得截断。

### 9.2 空标准文本规则

- 标准文本和识别文本都为空：错误率定义为 0。
- 标准文本为空但识别文本非空：不存在合理的有限比例分母。
- 该场景结果记录 `I` 数量，同时错误率字段使用 `null`，并产生诊断信息。
- 语料级错误率仍按全语料的 `sum(S+D+I) / sum(N)` 计算；若全语料 `sum(N)=0`，语料级错误率为 `null`。

不使用无穷大写入 JSON，避免跨语言解析问题。

### 9.3 动态规划与回溯

短文本使用完整 Levenshtein DP 矩阵，并保存回溯方向。时间复杂度为 `O(n*m)`，空间复杂度为 `O(n*m)`。

为确保多条最优路径时结果稳定，采用固定优先级：

```text
正确匹配 > 替换 > 删除 > 插入
```

该规则必须由单元测试固定。任何修改都会改变 S/D/I 展示和错误统计，需要视为行为变更。

### 9.4 长文本保护

- 为单条文本设置可配置的 DP 单元格上限。
- 超过阈值时提示用户按句切分，或启用线性空间对齐实现。
- 后续可实现 Hirschberg 算法以降低空间复杂度。
- 首版不得在超限时直接崩溃或无提示分配超大内存。

### 9.5 聚合统计

语料级 CER/WER 必须使用微平均：

```text
Corpus Error Rate = sum(S + D + I) / sum(N)
```

同时可以显示逐句错误率平均值，但必须标记为宏平均，且不能替代官方语料级结果。

附加统计：

- 总样本数、有效样本数、空样本数。
- C/S/D/I 总数。
- 最差样本排行。
- 高频替换对，例如“在 -> 再”。
- 高频删除单位。
- 高频插入单位。
- 错误率区间分布。

## 10. BLEU 实现设计

### 10.1 功能范围

- 语料级 BLEU。
- 逐句 BLEU，仅用于诊断。
- 1 到 4 阶 n-gram。
- 单参考和多参考。
- Brevity Penalty。
- 修改后的 n-gram 精确率。
- `zh`、`13a`、`none` tokenizer。
- 至少支持 `none`、`exp`、`floor` 平滑。
- 支持有效阶数配置。
- 输出可复现配置签名。

### 10.2 中文 tokenizer

中文必须支持 SacreBLEU 的 `zh` tokenizer 兼容行为，至少覆盖：

- CJK 字符切分。
- 中文标点。
- 中文与拉丁字符混排。
- 数字与标点组合。
- 全角和半角内容。

实现时必须阅读对应版本 SacreBLEU 的 tokenizer 行为，并建立黄金样例，不凭经验重新发明规则。

### 10.3 英文 tokenizer

`13a` 的标点和数字处理必须与 SacreBLEU 固定版本对齐。报告需记录兼容目标版本，避免 SacreBLEU 后续版本变化造成结果含义不清。

### 10.4 BLEU 签名

报告中记录类似以下信息：

```text
BLEU|nrefs:1|case:mixed|eff:no|tok:zh|smooth:exp|compat:sacrebleu-x.y
```

`compat` 表示测试对齐的 SacreBLEU 版本，而不是宣称本项目就是官方 SacreBLEU。

## 11. chrF 与 chrF++ 实现设计

### 11.1 默认配置

- 字符 n-gram 阶数：1 到 6。
- `beta=2`。
- 默认忽略空白。
- chrF++ 可增加词 n-gram，默认最高 2 阶。
- 支持语料级和逐句分数。

### 11.2 兼容性要求

- 明确字符 n-gram 的边界处理。
- 明确空白是否参与统计。
- 明确多参考聚合规则。
- 与固定版本 SacreBLEU 的 chrF 输出进行黄金数据比对。
- 报告中记录 `char_order`、`word_order`、`beta` 和空白配置。

## 12. COMETKiwi Marian 集成计划

### 12.1 集成边界

`bench-marian` 只实现运行时发现、模型验证、进程通信、批处理和结果解析。MT 核心通过抽象接口使用模型，不依赖具体命令格式。

```rust
pub trait SemanticMetricProvider: Send + Sync {
    fn metadata(&self) -> Result<MetricMetadata>;
    fn validate(&self) -> Result<ValidationReport>;
    fn score_batch(&self, samples: &[SemanticSample])
        -> Result<Vec<SemanticScore>>;
}
```

### 12.2 开发前验证任务

在接受模型许可并取得文件后，必须先完成一个独立的技术验证，不直接进入 GUI 集成：

1. 列出仓库文件、文件大小和 SHA-256。
2. 确认模型需要的 Marian 运行时名称和版本。
3. 确认词表、SentencePiece 或其他 tokenizer 文件。
4. 确认源文与译文的拼接格式和特殊 token。
5. 确认单条和批量输入格式。
6. 确认输出格式、分数范围和异常输出。
7. 在 Windows CPU 上运行固定样例。
8. 与原始 `wmt22-cometkiwi-da` 官方实现比对分数。
9. 测量启动时间、单条耗时、批量吞吐和峰值内存。
10. 确认 Marian 运行时及其依赖的分发许可证。

### 12.3 验证通过标准

- 固定样例可稳定重复运行。
- 输入顺序与输出顺序严格对应。
- 与权威实现的误差阈值经过书面确认。
- 空字符串、超长文本和不支持语言不会导致主程序崩溃。
- 子进程退出、超时和输出格式异常均能被识别。
- 模型版本及哈希可写入报告。
- Windows 发布包能够在未安装 Python 的机器运行。

如果无法满足以上条件，正式版应隐藏 COMETKiwi 功能，并将其保留为实验性适配器，不能返回未经验证的分数。

### 12.4 模型管理

程序不自动绕过 Hugging Face 门控，也不内置用户令牌。建议流程：

1. 用户自行登录 Hugging Face。
2. 用户阅读并接受模型许可。
3. 用户自行下载模型文件。
4. GUI 中选择本地模型目录。
5. 程序执行文件完整性和兼容性检查。
6. 验证通过后保存本地路径配置。

模型配置记录：

- 仓库名称。
- revision 或提交哈希。
- 主要文件 SHA-256。
- 模型许可证。
- Marian 运行时版本。
- 最后验证时间。

### 12.5 许可证处理

- 明确显示模型许可证为 CC BY-NC-SA 4.0。
- 首次启用模型时要求用户确认已阅读许可。
- 报告中标注模型名称和许可证。
- 不将模型文件提交到项目仓库。
- 不默认将模型权重打入安装包。
- 若产品计划用于商业场景，应在开发 COMETKiwi 正式集成前完成法律或授权评估。

## 13. 输入格式

### 13.1 ASR CSV

```csv
id,reference,hypothesis
1,我喜欢写代码,我喜欢代码
2,I love Rust,I like Rust
```

### 13.2 MT CSV

```csv
id,source,reference,hypothesis
1,Hello world,你好世界,你好，世界
2,How are you?,你好吗？,你怎么样？
```

### 13.3 JSONL

```json
{"id":"1","source":"Hello world","reference":"你好世界","hypothesis":"你好，世界"}
{"id":"2","source":"How are you?","reference":"你好吗？","hypothesis":"你怎么样？"}
```

### 13.4 TXT 双文件

- 标准文本文件和待评文本文件按行对应。
- 行数不一致时默认报错，不静默截断。
- 可选忽略空行，但必须对两个文件应用相同规则并显示预览。
- 文件编码第一版只正式支持 UTF-8 和 UTF-8 BOM。

### 13.5 导入验证

- 检查必填列。
- 检查 ID 重复。
- 检查空值。
- 显示前若干行预览和列映射。
- 报告跳过样本的行号和原因。
- CSV 解析错误需给出行列位置。
- 不允许因为单行错误导致已解析内容被错误地当作完整任务运行。

## 14. CLI 设计

可执行文件名建议为 `asrmtbench.exe`。

### 14.1 ASR 命令

```powershell
asrmtbench asr --reference ref.txt --hypothesis hyp.txt --unit char --report report.html
```

```powershell
asrmtbench asr --input samples.csv --id-column id --ref-column reference --hyp-column hypothesis --unit word
```

### 14.2 MT 命令

```powershell
asrmtbench mt --input samples.csv --metrics bleu,chrf --bleu-tokenizer zh
```

```powershell
asrmtbench mt --source samples/mt-source.txt --hypothesis samples/mt-hypothesis.txt --metrics cometkiwi --accept-cometkiwi-license
```

### 14.3 输出与退出码

- 默认在终端输出简短摘要。
- `--output-format json` 可将结果输出到标准输出。
- 日志默认写入标准错误，避免污染 JSON。
- `--report` 可指定 HTML、JSON 或 CSV 文件。
- `--fail-under` 可设置最低分数或最高错误率门槛。

建议退出码：

| 退出码 | 含义 |
|---|---|
| 0 | 执行成功且满足阈值 |
| 1 | 参数或输入错误 |
| 2 | 指标执行失败 |
| 3 | 模型不可用或模型验证失败 |
| 4 | 执行成功但未满足阈值 |
| 5 | 报告写入失败 |

## 15. GUI 设计

### 15.1 框架

首选 `egui/eframe`，原因是纯 Rust、Windows 发布简单、适合数据工具。GUI 不追求营销页面风格，第一屏直接进入工作台。

### 15.2 主布局

- 顶部工具栏：新建、打开、运行、停止、导出、设置。
- 左侧配置区：任务类型、数据源、指标、正规化、模型状态。
- 中间结果表：样本列表、分数、错误数量、筛选与排序。
- 右侧详情区：当前样本原文、正规化文本、对齐结果和诊断。
- 底部状态栏：进度、耗时、有效样本数、警告和模型状态。

### 15.3 ASR 对齐展示

- 正确：绿色或普通文本，并显示 `C`。
- 替换：红色，并显示 `S`。
- 删除：灰色删除线或红色浅底，并显示 `D`。
- 插入：黄色，并显示 `I`。
- 不能只依赖颜色，必须同时提供文字标记和图例。
- 支持“紧凑模式”和“上下对齐模式”。

示例：

```text
标准：我 爱 [代] 码
识别：我 爱 [带] 码
操作：C C  S   C
```

### 15.4 任务运行

- 评测任务在后台执行，不能阻塞 UI。
- 显示已处理数量和总数。
- 支持取消。
- 取消后保留已完成结果，但报告标注任务未完整结束。
- Marian 模型任务应限制并发，避免重复加载模型。
- GUI 关闭时如有运行任务，应提示用户确认。

### 15.5 易用性

- 导入后先显示数据预览和可用指标。
- 缺少 `source` 时自动禁用 COMETKiwi，并说明原因。
- 缺少 `reference` 时自动禁用 BLEU/chrF，并说明原因。
- 中文任务推荐 BLEU `zh`，英文任务推荐 `13a`。
- 自动推荐不应覆盖用户已经明确选择的配置。
- 所有报告均可在导出前选择路径和格式。

## 16. 报告设计

### 16.1 JSON 报告

JSON 是完整、稳定、机器可读的标准结果。HTML 和 CSV 均从 JSON 数据模型派生。

必须包含：

- Schema 版本。
- 程序版本、平台和运行时间。
- 输入文件信息及可选哈希。
- 完整配置快照。
- 指标版本和兼容签名。
- 模型名称、revision、哈希和许可证。
- 语料汇总。
- 逐样本结果。
- 对齐操作。
- 警告、错误和跳过原因。

### 16.2 CSV 报告

CSV 适合排序和二次分析，至少包含：

```text
id,reference,hypothesis,normalized_reference,normalized_hypothesis,score,correct,substitution,deletion,insertion,status,message
```

MT 根据启用指标增加 `bleu`、`chrf`、`cometkiwi` 列。

### 16.3 HTML 报告

HTML 报告默认生成单文件，内嵌样式、脚本和数据，支持离线打开。

页面结构：

1. 任务摘要。
2. 配置与复现信息。
3. 指标卡片。
4. 错误类型统计。
5. 分数分布。
6. 高频替换、删除和插入。
7. 可筛选逐句结果表。
8. 逐句对齐详情。
9. 警告和跳过记录。

大数据集超过配置阈值时，允许生成目录式报告：

```text
report/
├── index.html
├── data.json
└── assets/
```

报告必须转义用户文本，防止输入内容被当作 HTML 或脚本执行。

## 17. 错误处理与诊断

错误分层：

- `InputError`：文件、编码、字段、行数问题。
- `ConfigurationError`：不兼容或缺失配置。
- `MetricError`：指标算法执行失败。
- `ModelError`：模型缺失、版本错误、推理失败。
- `RuntimeError`：Marian 启动、通信、超时、退出异常。
- `ReportError`：报告生成或写入失败。

所有用户可见错误应包含：

- 发生了什么。
- 影响哪些样本或任务。
- 是否可以继续。
- 用户可以采取的具体操作。

日志不得记录 Hugging Face Token、用户敏感路径中的秘密内容或未经用户允许的完整私有数据集。

## 18. 性能与资源策略

### 18.1 纯 Rust 指标

- BLEU、chrF 和独立短句 ASR 可按样本并行。
- 语料聚合必须保证结果与并发顺序无关。
- 对浮点聚合采用稳定顺序或明确误差容限。
- 输入读取优先流式处理，避免无必要复制完整文件。

### 18.2 ASR 对齐

- 对齐结果展示需要保存编辑路径。
- 对只需语料总分的 CLI 快速模式，可提供不保存路径的低内存选项。
- 对超长样本实施 DP 单元格限制。

### 18.3 COMETKiwi

- 模型进程在单次任务内复用。
- 对输入按 token 或文本长度分桶并批处理，具体策略以兼容性验证结果为准。
- 并发数默认保守，避免 CPU 争用和内存峰值。
- 支持启动超时、单批超时和整体取消。

## 19. 测试计划

### 19.1 文本与 Unicode 测试

- 空字符串。
- 纯中文、纯英文、中英混合。
- 一个中文字符不被计算为三个 UTF-8 字节。
- NFC 与分解形式的组合音标。
- emoji、肤色修饰符和字素簇。
- 全角和半角字符。
- 多种 Unicode 空白。
- 标点保留和移除。

### 19.2 ASR 算法测试

- 全部正确。
- 单个替换、删除、插入。
- 全部删除和全部插入。
- 多条同成本最优路径。
- 重复 token。
- WER/CER 超过 100%。
- 空标准文本规则。
- 语料微平均和句级宏平均差异。
- 超长输入保护。

### 19.3 BLEU 测试

- 1 到 4 阶 n-gram。
- Brevity Penalty。
- 多参考译文。
- 极短句和零匹配。
- 各平滑方法。
- `zh` 中文、标点、中英混合。
- `13a` 英文标点和数字。
- 与固定版本 SacreBLEU 的黄金结果对齐。

### 19.4 chrF 测试

- 字符 n-gram 阶数。
- `beta` 参数。
- 空白处理。
- chrF++ 词 n-gram。
- 多参考。
- 与固定版本 SacreBLEU 的黄金结果对齐。

### 19.5 COMETKiwi 测试

- 模型目录缺失。
- 文件损坏或哈希不符。
- 运行时缺失或版本不符。
- 启动失败、超时、异常退出。
- 输出条数不一致。
- 非数值、越界分数和格式错误。
- 固定样例与权威实现分数对比。
- 取消任务后子进程清理。

### 19.6 输入输出测试

- CSV 引号、换行和逗号。
- UTF-8 BOM。
- TXT 行数不一致。
- JSONL 单行错误。
- 重复 ID。
- HTML 转义。
- JSON Schema 兼容性。
- Windows 长路径和中文路径。

### 19.7 GUI 测试

- 不同窗口尺寸下无重叠。
- 长文本换行和横向滚动。
- 大数据集分页或虚拟列表。
- 运行、取消、失败和完成状态。
- 指标可用性随列映射正确变化。
- 报告导出和错误提示。

## 20. 构建与发布

### 20.1 产物

建议发布 ZIP 和可选安装包：

```text
AsrMtBench-x.y.z-windows-x64/
├── asrmtbench-gui.exe
├── asrmtbench.exe
├── runtimes/
├── licenses/
├── README.txt
└── config.example.toml
```

模型目录不包含在默认发布包中。

### 20.2 Windows 支持

- 第一目标平台：Windows 10/11 x64。
- 在干净 Windows 环境验证，无 Rust、Python 和开发工具也能运行纯 Rust 指标。
- 若 Marian 需要动态库，发布包必须包含允许分发的必要运行时文件。
- GUI 和 CLI 显示相同版本号和构建提交信息。

### 20.3 可复现性

- 提交 `Cargo.lock`。
- 发布构建使用锁定依赖。
- 报告记录应用版本和 Git 提交。
- 模型报告记录 revision 和哈希。
- 算法兼容目标版本写入报告。

## 21. 安全与隐私

- 默认所有评测在本机进行。
- 不自动上传输入文本、报告或日志。
- 不收集遥测，除非未来明确设计为可选功能。
- 报告生成时转义 HTML。
- 子进程参数不拼接为 shell 命令，使用结构化参数调用。
- 模型路径和输入路径通过标准路径 API 处理。
- 不在日志中输出令牌和秘密配置。
- 下载模型如未来由程序支持，必须校验 HTTPS、哈希和目标路径。

## 22. 分阶段实施计划

### 阶段 0：项目初始化与指标规范冻结

任务：

- 创建 Cargo Workspace 和各 crate。
- 配置格式化、静态检查和测试命令。
- 定义核心输入、配置、结果和错误类型。
- 固定 ASR tie-breaking 规则。
- 固定 SacreBLEU 兼容目标版本。
- 建立基础 fixtures 和 JSON Schema 草案。

验收：

- Workspace 可构建。
- 所有 crate 依赖方向符合架构。
- 核心数据结构可序列化。
- 文档与代码中的指标定义一致。

### 阶段 1：ASR 核心与 CLI MVP

任务：

- 实现文本正规化。
- 实现 char、word 和 grapheme 切分。
- 实现 Levenshtein DP 和稳定回溯。
- 实现 CER/WER 句级和语料级统计。
- 实现 TXT、CSV 输入。
- 实现 ASR CLI 和 JSON 输出。
- 编写 Unicode 与编辑路径测试。

验收：

- 中文字符不按字节计算。
- S/D/I 数量与编辑路径一致。
- CLI 可完成单条和批量任务。
- 所有边界测试通过。

### 阶段 2：报告系统

任务：

- 固定报告 JSON Schema v1。
- 实现 JSON 和 CSV 报告。
- 实现单文件 HTML 报告。
- 实现错误颜色、文字标签和逐句详情。
- 实现常见替换、删除、插入统计。

验收：

- HTML 可离线打开。
- 用户文本被正确转义。
- 三种报告数据一致。
- 报告包含完整复现参数。

### 阶段 3：MT 字面指标

任务：

- 实现 BLEU 核心算法。
- 实现 `none`、`13a`、`zh` tokenizer。
- 实现平滑和多参考。
- 实现 chrF 和 chrF++。
- 建立 SacreBLEU 黄金结果。
- 接入 MT CLI 和报告。

验收：

- 中英文黄金样例在容差内与权威实现一致。
- 报告显示完整指标配置签名。
- 缺少必需输入列时给出明确错误。

### 阶段 4：GUI 工作台

任务：

- 实现任务类型和数据导入。
- 实现列映射和数据预览。
- 实现指标与正规化配置。
- 实现后台任务、进度和取消。
- 实现结果表、筛选排序和对齐详情。
- 实现报告导出。

验收：

- GUI 与 CLI 对同一输入输出一致。
- UI 在主要窗口尺寸下无重叠。
- 长文本和大列表可用。
- 任务失败不会导致 GUI 崩溃。

### 阶段 5：COMETKiwi 技术验证

任务：

- 用户接受许可后获取模型。
- 完成第 12.2 节全部验证。
- 建立权威实现对比数据。
- 确认 Marian Windows 运行时和发布许可。
- 形成独立验证报告。

验收：

- 满足第 12.3 节全部标准后才能进入阶段 6。
- 未通过则记录阻塞原因，不在正式版启用模型。

### 阶段 6：COMETKiwi 产品集成

任务：

- 实现模型目录配置和校验。
- 实现 Marian 子进程生命周期管理。
- 实现批量评分、进度、取消和超时。
- 接入 CLI、GUI 和报告。
- 增加许可证提示。

验收：

- 无 Python 环境可运行。
- 模型异常有明确诊断。
- 报告可复现模型版本。
- 固定数据集结果满足验证误差要求。

### 阶段 7：发布与验收

任务：

- Windows Release 构建。
- ZIP 和安装包制作。
- 干净环境测试。
- 性能和内存基准。
- 第三方许可证汇总。
- 用户手册和示例数据。

验收：

- Windows 10/11 x64 可直接运行。
- 纯 Rust 指标不要求 Python。
- GUI、CLI 和报告结果一致。
- 所有必需测试通过。
- 发布包许可证完整。

## 23. 建议里程碑

| 里程碑 | 交付内容 | 依赖 |
|---|---|---|
| M1 | ASR 核心、CLI、JSON | 阶段 0～1 |
| M2 | ASR HTML/CSV 报告 | 阶段 2 |
| M3 | BLEU `zh`/`13a`、chrF++ | 阶段 3 |
| M4 | GUI 可用版本 | 阶段 4 |
| M5 | COMETKiwi 兼容性结论 | 阶段 5 |
| M6 | 完整 Windows 发布版 | 阶段 6～7，阶段 6 可按验证结果移除 |

## 24. 开发完成定义

单个功能只有同时满足以下条件才算完成：

- 行为和指标定义有文档。
- 核心代码有单元测试。
- 边界输入有测试。
- CLI 或 GUI 有可操作入口。
- 结果可写入标准 JSON 报告。
- 错误信息对用户可理解。
- 不引入未审查许可证的依赖或模型。
- 格式化、静态检查和相关测试通过。

## 25. 开发前待确认事项

以下问题不阻塞 ASR、BLEU、chrF 和基础 GUI 开发，但会影响最终产品：

1. 产品是否涉及商业用途。若涉及，COMETKiwi 的 CC BY-NC-SA 4.0 是关键风险。
2. 首版是否必须支持 XLSX，当前计划放在后续功能。
3. COMETKiwi 可接受的模型体积、内存和 CPU 推理时延。
4. 是否需要 Windows ARM64，当前只规划 x64。
5. HTML 报告的最大预期样本数量，用于确定单文件报告阈值。
6. 是否需要繁简转换、数字口语化等领域正规化规则。

## 26. 推荐的下一步

后续开始开发时，建议严格从阶段 0 开始，不先接 GUI 或模型。第一批代码应完成 Workspace、公共数据结构、Unicode 正规化和带回溯的 ASR 对齐算法。ASR 核心稳定后再开发报告和 MT 指标，可以尽早得到可验证、可使用的 CLI 版本，并降低后续界面与模型集成风险。
