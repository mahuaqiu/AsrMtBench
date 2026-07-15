# AsrMtBench GUI 重写与 ASR 指标/IO 收紧设计

**日期：** 2026-07-15  
**状态：** 已确认（brainstorming）  
**实现路径：** 方案 2 — GUI 壳一步到位重写；评测内核扩展并复用  

## 1. 背景与问题

当前 AsrMtBench 存在以下产品问题：

1. **GUI 观感过时**：egui 默认皮肤，缺少现代层次与主题色。  
2. **ASR 指标与用户预期不符**：界面暴露「字符 / 单词 / 字素」；用户实际需要 **字/词错误率 + SER + 专有名词准确率（Entity P/R/F1）**。SER 与 Entity **尚未实现**。  
3. **输出报告路径不清晰**：未选路径时不落盘，用户不知道文件去向。  
4. **输出选择错误交互**：使用「保存文件」对话框；用户要求 **只选文件夹**，由程序自动生成文件名。  

用户确认：**不需要旧格式兼容**（CSV/JSONL 输入、CSV 导出、旧报告消费者兼容策略均可按新口径切断）。

## 2. 目标

- 用 **方案 2** 重写 GUI：浅色靛蓝现代工作台，左约 30% / 右结果区，指标卡 + 整段着色对照。  
- ASR：**按语言**自动决定切分单位；固定计算 CER/WER、SER、Entity P/R/F1；展示总字/词数与总句数。  
- IO：**仅 UTF-8 TXT**；报告 **HTML + JSON**；GUI 仅自动写 HTML 到文件夹（默认 `reports/`）。  
- GUI 与 CLI **共用内核**，禁止在界面层重算指标。

## 3. 非目标

- 不换成 WebView / 浏览器壳。  
- 不做浅/深主题切换（固定浅色靛蓝）。  
- 不做任务历史、多参考 MT、字素单位产品入口。  
- 不把 COMETKiwi 升为正式默认能力（仍实验性 + 许可确认）。  
- 不做 Entity 明细表 GUI（JSON 报告可带明细）。  
- 不做旧 CSV/JSONL/CSV 报告兼容层。

## 4. 架构与模块边界

### 4.1 Crate 职责

```text
bench-gui (重写)
  theme / layout / widgets / views / workers
       │
       ├── bench-asr   → CER/WER + SER + Entity P/R/F1 + 对齐
       ├── bench-mt    → BLEU/chrF/chrF++/COMETKiwi 编排
       ├── bench-io    → 仅 TXT 读入
       ├── bench-report→ HTML + JSON（删除 CSV）
       └── bench-core  → 数据模型 / 配置 / 报告结构（新口径）
```

### 4.2 GUI 内部结构（替换单文件堆叠）

| 模块 | 职责 |
|---|---|
| `theme` | 颜色 token、圆角、间距、字体、egui Visuals |
| `app` | 状态机、任务类型、运行/取消、默认窗口 1280×800 |
| `widgets` | 指标卡、路径行、语言切换、文件夹选择、着色文本 |
| `views::config` | 左侧 ASR/MT 配置 |
| `views::results` | 右侧指标卡 + 连续整段对照 |
| `workers` | 后台线程评测与写报告、取消通道 |

建议目录：

```text
crates/bench-gui/src/
  main.rs
  app.rs
  theme.rs
  widgets/
  views/
  workers.rs
```

旧巨型 `main.rs` 删除/替换，不保留并行两套 UI。

### 4.3 兼容策略

**采用全新口径，不做旧版兼容。**

- 报告 schema 按新字段定义（可直接使用新 `schema_version`，如 `"2"`）。  
- 删除 CSV/JSONL 输入与 CSV 导出 API 及文档引用。  
- CLI 与 GUI 同步新规则。

## 5. ASR 指标定义

### 5.1 语言选择（替代单位三选一）

| 用户选择 | 内部 `AsrUnit` | 主错误率展示名 | 总量卡片 |
|---|---|---|---|
| 中文 | `Character`（Unicode `.chars()`） | 字错率 CER | 总字数 = `total_reference_units` |
| 英文 | `Word`（Unicode 空白分词） | 词错率 WER | 总词数 = `total_reference_units` |

- GUI **不暴露** Character / Word / Grapheme。  
- 字素实现可留在 `bench-text`，本轮无产品入口。  
- 正规化沿用中文 CER / 英文 WER 现有默认；GUI 本轮不暴露高级正规化开关。

### 5.2 CER / WER（沿用）

- 单句：`(S + D + I) / N`，`N` 为标准侧 units；`N=0` 且 hyp 非空 → `error_rate = null`。  
- 语料级：微平均 `sum(S+D+I) / sum(N)`。  
- 对齐回溯优先级：`正确 > 替换 > 删除 > 插入`。  
- DP 有 `alignment.max_cells` 上限，超限返回错误。

### 5.3 SER（句错率）— 定义 B

- `error_rate` 存在且 `> 0` → 错误句。  
- `error_rate == 0` → 正确句。  
- `error_rate == null` → **计为错误句**（保守，单测钉死）。  
- `SER = 错误句数 / 总句数`。  
- 总句数 = 行对齐样本数。

### 5.4 Entity Accuracy — Precision / Recall / F1

**输入**

- 可选 `entities.txt`，一行一个实体词。  
- 未提供 → Entity 展示 `—`，报告字段 `null`，不报错。

**范围与匹配**

- 整份语料汇总计数（非按句宏平均）。  
- 英文：正规化后空白分词，**整词**计数；大小写与 WER 正规化一致（默认小写）。  
- 中文：词表项作**完整连续子串**计数（「华为」≠「华未」）。  
- 读入实体时 **去重且保序**。  
- `ref_count=0 且 hyp_count=0` 的实体不参与合计。

**公式（每个实体 e 后求和）**

- `tp = min(ref, hyp)`，`fn = max(ref-hyp,0)`，`fp = max(hyp-ref,0)`  
- `P = TP/(TP+FP)`，`R = TP/(TP+FN)`，`F1 = 2PR/(P+R)`  
- 分母为 0 时对应指标为 `null`

**展示**

- 主卡片 Entity F1，副文案 `P · R`。  
- GUI 不做实体明细表；JSON 可带 per-entity 明细。

### 5.5 汇总卡片（固定 5 张）

1. CER 或 WER（主 % + S/D/I）  
2. SER（主 % +「x 句有错」）  
3. Entity F1（或 `—`）  
4. 总字数 / 总词数  
5. 总句数  

不展示独立「样本数」卡片。

### 5.6 整段对照着色

- 同一滚动区，一句接一句；每句 **上原文 / 下识别**。  
- 句间浅分隔线。  
- **无**句编号、**无**单句 CER、**无**替换说明文字。  
- **正确不着色**。

| 操作 | 原文行 | 识别行 |
|---|---|---|
| Correct | 不着色 | 不着色 |
| Substitute | 红底标标准 unit | 红底/红字标 hyp unit |
| Delete | 橙底 + 删除线 | 识别行对应位置不插入字符（仅原文行可见漏识） |
| Insert | 原文行对应位置不插入字符 | 蓝底 + 下划线 |

### 5.7 数据模型（概念）

`EvaluationSummary` 扩展：

- 保留：`total_samples`、`total_reference_units`、S/D/I、`error_rate`  
- 新增：`sentence_error_rate`、`error_sentences`  
- 新增：`entity: Option<EntityMetrics>`（precision/recall/f1/tp/fp/fn 等）  
- 配置侧：`language: Chinese | English`（映射 unit + 展示标签）

## 6. IO、MT 输入与报告导出

### 6.1 输入总原则

- 正式输入 **仅 UTF-8 TXT**。  
- 删除 CSV / JSONL / NDJSON 产品输入路径。  
- 语料：一行一条样本。行对齐文件行数必须一致。  
- 空行：按行保留；两端 trim 后仍占位并对齐（实现单测钉死）。

### 6.2 ASR 文件

| 文件 | 必选 | 说明 |
|---|---|---|
| reference.txt | 是 | 一行一句 |
| hypothesis.txt | 是 | 一行一句，与标准行数相等 |
| entities.txt | 否 | 一行一词 |

样本 `id`：按行号统一生成（实现时固定一种格式，如从 `1` 起）。

### 6.3 MT 文件（按指标动态）

| 指标 | source | reference | hypothesis |
|---|---|---|---|
| BLEU / chrF / chrF++ | 否 | 是 | 是 |
| COMETKiwi | 是 | 否 | 是 |
| 多选 | 并集 | 并集 | 总是 |

- GUI 按勾选动态显示文件行。  
- 至少选一个指标。  
- 本轮 **不做多参考**。  
- COMETKiwi 仍要模型目录、Marian 路径、许可勾选。

### 6.4 导出

**GUI**

- 只选 **文件夹**（`pick_folder`），永不选文件。  
- 未选 → 默认 `reports/`（相对 cwd；不存在则创建）。  
- 选了 → 写入该目录。  
- 格式 **仅 HTML**。  
- 文件名自动：`asr-report-YYYYMMDD-HHMMSS.html` / `mt-report-YYYYMMDD-HHMMSS.html`。  
- 完成后状态栏提示 **绝对路径**。

**CLI**

- 参数指定路径与格式；支持 HTML / JSON。  
- 删除 CSV 导出。

**写失败**

- 评测已完成则界面仍展示结果，状态标明报告写入失败原因。

### 6.5 API 收敛

- `bench-io`：`read_asr_txt_pair`、`read_entity_lexicon`、`read_mt_txt_set` 等。  
- `bench-report`：保留 HTML/JSON writer；删除 CSV writer。

## 7. GUI 交互与视觉

### 7.1 窗口与布局

- 默认 **1280×800**。  
- 顶栏：标题 · ASR/MT · 运行 · 停止。  
- 左约 **30%**（可拖拽，最小约 260px），右结果。  
- 底栏状态 + 运行中 spinner。  
- Windows：`windows_subsystem = "windows"`；加载系统中文字体。

### 7.2 主题 Token（浅色靛蓝）

| Token | 值（建议） |
|---|---|
| bg_app | `#F1F5F9` |
| bg_panel | `#FFFFFF` |
| border | `#E2E8F0` |
| text | `#0F172A` |
| text_muted | `#64748B` / `#94A3B8` |
| primary | `#4F46E5` |
| primary_soft | `#EEF2FF` |
| accent_ser | `#0EA5E9` |
| accent_entity | `#7C3AED` |
| err_sub | `#FECACA` / `#B91C1C` |
| err_del | `#FED7AA` / `#9A3412` + 删除线 |
| err_ins | `#BFDBFE` / `#1E40AF` + 下划线 |

卡片圆角约 12px，控件约 8px，轻阴影。

### 7.3 ASR 配置顺序

语言芯片 → 标准 TXT → 识别 TXT → 实体（可选）→ 输出文件夹。

### 7.4 MT 配置顺序

指标勾选 → 动态文件行 → BLEU tokenizer → COMETKiwi 区块 → 输出文件夹。

### 7.5 结果区

- 5 张指标卡。  
- 整段对照滚动区（规则见 §5.6）。  
- 空态：「运行后在此显示对照」。  
- 切换 ASR/MT 时 **清空结果**，避免语义混淆。  
- MT 句级展示明文（源/参/译），**不做** ASR 式 S/D/I 着色。

### 7.6 运行流

校验 → 后台读 TXT → 评测 → 写 HTML → 更新 UI；支持取消。

## 8. 错误处理

| 场景 | 行为 |
|---|---|
| 缺必填 TXT / 行数不一致 | 不启动，明确文案 |
| 实体路径填了但读失败 | 报错；未填则跳过 Entity |
| 输出目录不可写 | 可展示评测结果 + 写失败状态 |
| 矩阵超限 | 错误返回，不崩溃 |
| 停止 | 协作取消，保留已完成策略 |
| MT 无指标 | 不启动 |
| COMETKiwi 缺许可/模型/runtime | 明确错误 |
| 0 行语料 | 报错或空态，不写无意义报告 |

## 9. 测试与验收

### 9.1 内核单测

- 中英文 CER/WER 微平均回归。  
- SER：全对、部分错、`null` 句计错。  
- Entity：设计讨论样例钉死 P/R/F1；中英匹配规则各至少一组；无词典 → `None`。

### 9.2 IO / 报告

- 行数不一致错误。  
- 实体去重保序。  
- MT 动态文件要求。  
- HTML/JSON 含新字段；无 CSV API。

### 9.3 GUI 手工清单

- 主题与布局接近确认 mock。  
- 只选文件夹；默认 `reports/` 且状态栏绝对路径。  
- 对照区只标错，无编号/单句分/说明。  
- 指标卡为 5 项（无独立样本数）。

## 10. 文档与样例同步

实现时更新：

- `docs/IMPLEMENTATION_PLAN.md`（权威产品/算法决策）  
- `docs/USER_GUIDE.md`  
- `CLAUDE.md`  
- `docs/RELEASE_ACCEPTANCE.md`  
- `samples/`：纯 TXT + 实体样例；移除对 CSV/JSONL 的依赖说明  

## 11. 实施顺序（供 writing-plans）

1. `bench-core` 模型与 schema  
2. `bench-asr` SER + Entity + 测试  
3. `bench-io` TXT-only + 实体/MT 集  
4. `bench-report` 去 CSV、HTML/JSON 字段  
5. CLI 对齐  
6. GUI 重写接内核  
7. 文档 / 样例 / 发布验收  

## 12. 风险

| 风险 | 缓解 |
|---|---|
| egui 着色对齐成本 | 先 unit 序列双行渲染，再调间距 |
| 中文子串误匹配 | 文档写明；单测覆盖；不做 NER |
| `reports/` 相对 cwd 难找 | 状态栏绝对路径 + 用户指南 |
| GUI 重写回归 | 内核单测锁指标 + 手工清单 |

## 13. 已确认的产品决策摘要

| 决策点 | 结论 |
|---|---|
| 实现路径 | 方案 2 GUI 重写 |
| 视觉 | 浅色靛蓝；左约 30%；默认 1280×800 |
| 单位 UI | 不暴露；改语言中文/英文 |
| SER | 定义 B（句 error_rate>0 或 null 算错） |
| Entity | 全局词典每行一词；整库计数；P/R/F1；英整词/中子串 |
| 导出 GUI | 可选文件夹；默认 reports/；仅 HTML；自动文件名 |
| 输入 | 仅 TXT |
| 输出格式 | HTML + JSON；删 CSV |
| 兼容 | 不要旧兼容 |
| 对照 UI | 连续整段；只标错；无编号/单句分/说明 |

## 14. 参考 mock

brainstorming 视觉 companion 产出（本地）：

- `.superpowers/brainstorm/*/content/visual-style*.html`  
- `.superpowers/brainstorm/*/content/result-view-v4.html`  

（`.superpowers/` 已加入 `.gitignore`，不入库。）
