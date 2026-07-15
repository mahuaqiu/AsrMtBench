# AsrMtBench GUI 重写与 ASR 指标/IO 收紧 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 按 `docs/superpowers/specs/2026-07-15-asrmtbench-gui-asr-redesign-design.md` 一步到位重写 GUI（浅色靛蓝工作台），ASR 改为语言驱动 CER/WER 并新增 SER 与 Entity P/R/F1，输入仅 TXT，GUI 仅向文件夹自动导出 HTML，删除 CSV/JSONL 产品路径。

**Architecture:** 评测逻辑只在 `bench-asr` / `bench-mt`；`bench-core` 扩展数据模型；`bench-io` 收敛为 TXT；`bench-report` 只保留 HTML/JSON 并更新 ASR HTML 着色；`bench-cli` 与 GUI 共用内核；`bench-gui` 按模块重写（theme/widgets/views/workers），后台线程评测，不重算指标。

**Tech Stack:** Rust 2024 workspace、egui/eframe、rfd、serde、clap；Windows 优先。

## Global Constraints

- 语言：用户可见文案与代码注释使用中文；标识符可用英文。
- 不兼容旧 CSV/JSONL 输入、CSV 导出；报告 schema 升为 `"2"`。
- 中文 CER 禁止按字节计数；对齐优先级 `正确 > 替换 > 删除 > 插入`。
- GUI/CLI 禁止重复实现指标算法。
- PowerShell 下优先 `cargo test -p <crate>`；涉及 Python 时先激活项目 venv（本计划以 Rust 为主）。
- 权威规格：`docs/superpowers/specs/2026-07-15-asrmtbench-gui-asr-redesign-design.md`。

## File Map

| 路径 | 动作 | 职责 |
|---|---|---|
| `crates/bench-core/src/lib.rs` | 修改 | `AsrLanguage`、`EntityMetrics`、扩展 `EvaluationSummary`/`AsrEvaluationConfig`、`REPORT_SCHEMA_VERSION="2"` |
| `crates/bench-asr/src/lib.rs` | 修改 | SER；`evaluate_samples` 接实体词表；Entity P/R/F1 |
| `crates/bench-io/src/lib.rs` | 修改 | 删除 CSV/JSONL 读入；`read_entity_lexicon`；`read_mt_txt_set`；保留/收紧 `read_asr_txt_pair` |
| `crates/bench-report/src/lib.rs` | 修改 | 删除 CSV writer |
| `crates/bench-report/src/html.rs` | 修改 | 新汇总卡 + 整段只标错对照 |
| `crates/bench-cli/src/main.rs` | 修改 | language/entities/TXT-only；输出 html/json |
| `crates/bench-gui/src/*` | 重写 | 见 Task 7–9 |
| `samples/*` | 修改 | 纯 TXT + entities；删 asr.csv 依赖；补 MT TXT |
| `docs/IMPLEMENTATION_PLAN.md` 等 | 修改 | 与规格对齐 |
| `CLAUDE.md` | 修改 | 命令与约束 |

---

### Task 1: bench-core 数据模型扩展

**Files:**
- Modify: `crates/bench-core/src/lib.rs`

**Interfaces:**
- Produces:
  - `REPORT_SCHEMA_VERSION = "2"`
  - `enum AsrLanguage { Chinese, English }`
  - `impl AsrLanguage { pub fn unit(&self) -> AsrUnit; pub fn default_normalization(&self) -> NormalizationConfig; pub fn error_rate_label(&self) -> &'static str; pub fn units_label(&self) -> &'static str; }`
  - `struct EntityMetrics { pub precision: Option<f64>, pub recall: Option<f64>, pub f1: Option<f64>, pub tp: usize, pub fp: usize, pub fn_: usize, pub per_entity: Vec<EntityCount> }`（`fn_` 字段 serde rename 为 `"fn"`）
  - `struct EntityCount { pub entity: String, pub reference_count: usize, pub hypothesis_count: usize, pub tp: usize, pub fp: usize, pub fn_: usize }`
  - `AsrEvaluationConfig` 增加 `pub language: AsrLanguage`（保留 `unit`，由 language 填充，便于内核仍用 unit）
  - `EvaluationSummary` 增加 `pub sentence_error_rate: Option<f64>`, `pub error_sentences: usize`, `pub entity: Option<EntityMetrics>`

- [ ] **Step 1: 扩展类型与默认值**

在 `crates/bench-core/src/lib.rs`：

```rust
pub const REPORT_SCHEMA_VERSION: &str = "2";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AsrLanguage {
    Chinese,
    English,
}

impl AsrLanguage {
    pub fn unit(self) -> AsrUnit {
        match self {
            Self::Chinese => AsrUnit::Character,
            Self::English => AsrUnit::Word,
        }
    }

    pub fn default_normalization(self) -> NormalizationConfig {
        match self {
            Self::Chinese => NormalizationConfig {
                unicode: UnicodeNormalizationForm::Nfc,
                lowercase: false,
                trim: true,
                collapse_whitespace: true,
                remove_punctuation: false,
                ignore_spaces: true,
            },
            Self::English => NormalizationConfig {
                unicode: UnicodeNormalizationForm::Nfc,
                lowercase: true,
                trim: true,
                collapse_whitespace: true,
                remove_punctuation: false,
                ignore_spaces: false,
            },
        }
    }

    pub fn error_rate_label(self) -> &'static str {
        match self {
            Self::Chinese => "字错率 CER",
            Self::English => "词错率 WER",
        }
    }

    pub fn units_label(self) -> &'static str {
        match self {
            Self::Chinese => "总字数",
            Self::English => "总词数",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EntityCount {
    pub entity: String,
    pub reference_count: usize,
    pub hypothesis_count: usize,
    pub tp: usize,
    pub fp: usize,
    #[serde(rename = "fn")]
    pub fn_: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EntityMetrics {
    pub precision: Option<f64>,
    pub recall: Option<f64>,
    pub f1: Option<f64>,
    pub tp: usize,
    pub fp: usize,
    #[serde(rename = "fn")]
    pub fn_: usize,
    pub per_entity: Vec<EntityCount>,
}
```

更新：

```rust
pub struct AsrEvaluationConfig {
    pub language: AsrLanguage,
    pub unit: AsrUnit,
    pub normalization: NormalizationConfig,
    pub alignment: AlignmentConfig,
}

impl Default for AsrEvaluationConfig {
    fn default() -> Self {
        let language = AsrLanguage::Chinese;
        Self {
            language,
            unit: language.unit(),
            normalization: language.default_normalization(),
            alignment: AlignmentConfig::default(),
        }
    }
}

pub struct EvaluationSummary {
    pub total_samples: usize,
    pub valid_samples: usize,
    pub total_reference_units: usize,
    pub total_hypothesis_units: usize,
    pub correct: usize,
    pub substitutions: usize,
    pub deletions: usize,
    pub insertions: usize,
    pub error_rate: Option<f64>,
    pub error_sentences: usize,
    pub sentence_error_rate: Option<f64>,
    pub entity: Option<EntityMetrics>,
}
```

- [ ] **Step 2: 编译检查**

Run: `cargo check -p bench-core`
Expected: 可能因下游未更新而失败；若仅 core 通过更好。继续 Task 2 时一并修编译。

- [ ] **Step 3: 先修下游最小编译断裂（占位字段）**

在所有构造 `EvaluationSummary` / `AsrEvaluationConfig` 的位置补字段，使 workspace 能编译：

- `crates/bench-asr/src/lib.rs` summary 初始化补 `error_sentences: 0, sentence_error_rate: None, entity: None`
- `AsrEvaluationConfig { unit, ..Default::default() }` 或显式带 `language`
- GUI/CLI 暂时仍可用 `Default` / 补字段

Run: `cargo check --workspace`
Expected: PASS（功能未全，但能编过）

- [ ] **Step 4: Commit**

```powershell
git add crates/bench-core/src/lib.rs crates/bench-asr/src/lib.rs crates/bench-gui/src/main.rs crates/bench-cli/src/main.rs
git commit -m "feat(core): ASR 语言/Entity/SER 字段与 schema v2"
```

---

### Task 2: bench-asr 计算 SER

**Files:**
- Modify: `crates/bench-asr/src/lib.rs`
- Test: 同文件 `#[cfg(test)]`

**Interfaces:**
- Consumes: `EvaluationSummary` 新字段
- Produces: `evaluate_samples` 填充 `error_sentences`、`sentence_error_rate`

- [ ] **Step 1: 写失败测试**

在 `bench-asr` tests 中新增：

```rust
#[test]
fn ser_全对为零() {
    let samples = vec![
        sample("今天去上海开会", "今天去上海开会"),
        sample("明天讨论方案", "明天讨论方案"),
    ];
    let (_, summary) = evaluate_samples(&samples, &config(AsrUnit::Character)).unwrap();
    assert_eq!(summary.error_sentences, 0);
    assert_eq!(summary.sentence_error_rate, Some(0.0));
}

#[test]
fn ser_按句错误率大于零计错() {
    let samples = vec![
        sample("今天去上海开会", "今天去上海开会"),
        sample("我爱代码", "我爱写代码"), // 有插入
    ];
    let (_, summary) = evaluate_samples(&samples, &config(AsrUnit::Character)).unwrap();
    assert_eq!(summary.total_samples, 2);
    assert_eq!(summary.error_sentences, 1);
    assert_eq!(summary.sentence_error_rate, Some(0.5));
}

#[test]
fn ser_空参考且识别非空计为错误句() {
    let samples = vec![sample("", "有内容")];
    let (results, summary) = evaluate_samples(&samples, &config(AsrUnit::Character)).unwrap();
    assert_eq!(results[0].error_rate, None);
    assert_eq!(summary.error_sentences, 1);
    assert_eq!(summary.sentence_error_rate, Some(1.0));
}
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p bench-asr ser_ -- --nocapture`
Expected: FAIL（字段为 0/None 或编译后断言失败）

- [ ] **Step 3: 实现 SER 汇总**

在 `evaluate_samples` 循环中：

```rust
let is_error_sentence = match result.error_rate {
    Some(rate) => rate > 0.0,
    None => true, // 空参考等
};
if is_error_sentence {
    summary.error_sentences += 1;
}
// 循环后：
if summary.total_samples > 0 {
    summary.sentence_error_rate =
        Some(summary.error_sentences as f64 / summary.total_samples as f64);
}
```

- [ ] **Step 4: 测试通过**

Run: `cargo test -p bench-asr`
Expected: PASS（含旧测与 SER）

- [ ] **Step 5: Commit**

```powershell
git add crates/bench-asr/src/lib.rs
git commit -m "feat(asr): 语料级 SER 句错率"
```

---

### Task 3: bench-asr Entity P/R/F1

**Files:**
- Modify: `crates/bench-asr/src/lib.rs`

**Interfaces:**
- Produces:
  - `pub fn evaluate_samples(samples: &[AsrSample], config: &AsrEvaluationConfig, entities: Option<&[String]>) -> Result<(Vec<AsrSampleResult>, EvaluationSummary), AsrError>`
  - 或新增重载 `evaluate_samples_with_entities`；**本计划采用改签名并更新全部调用点**。
  - `fn compute_entity_metrics(reference_corpus: &str, hypothesis_corpus: &str, entities: &[String], language: AsrLanguage) -> EntityMetrics`

- [ ] **Step 1: 写失败测试（规格样例）**

```rust
#[test]
fn entity_prf_规格样例() {
    // 标准：我从北京飞往上海见华为的客户 / 北京天气很好 / 今天去上海开会
    // 识别：我从北京飞往上海见华未的客户 / 南京天气很好 / 今天去上海开会
    // 实体：北京 上海 华为 → TP=3 FN=2 FP=0 → P=1 R=0.6 F1=0.75
    let samples = vec![
        sample("我从北京飞往上海见华为的客户", "我从北京飞往上海见华未的客户"),
        sample("北京天气很好", "南京天气很好"),
        sample("今天去上海开会", "今天去上海开会"),
    ];
    let entities = vec!["北京".into(), "上海".into(), "华为".into()];
    let mut cfg = config(AsrUnit::Character);
    cfg.language = AsrLanguage::Chinese;
    cfg.normalization = AsrLanguage::Chinese.default_normalization();
    let (_, summary) = evaluate_samples(&samples, &cfg, Some(&entities)).unwrap();
    let entity = summary.entity.expect("应有 entity");
    assert_eq!(entity.tp, 3);
    assert_eq!(entity.fn_, 2);
    assert_eq!(entity.fp, 0);
    assert!((entity.precision.unwrap() - 1.0).abs() < 1e-9);
    assert!((entity.recall.unwrap() - 0.6).abs() < 1e-9);
    assert!((entity.f1.unwrap() - 0.75).abs() < 1e-9);
}

#[test]
fn entity_无词表为_none() {
    let samples = vec![sample("北京", "北京")];
    let (_, summary) = evaluate_samples(&samples, &config(AsrUnit::Character), None).unwrap();
    assert!(summary.entity.is_none());
}

#[test]
fn entity_英文整词不匹配子串() {
    let samples = vec![sample("I love New York city", "I love New Yorkshire")];
    // 词表 "York" 不应匹配 Yorkshire 的子串（整词）
    let entities = vec!["York".into()];
    let mut cfg = config(AsrUnit::Word);
    cfg.language = AsrLanguage::English;
    cfg.normalization = AsrLanguage::English.default_normalization();
    let (_, summary) = evaluate_samples(&samples, &cfg, Some(&entities)).unwrap();
    let entity = summary.entity.unwrap();
    // 正规化小写后，reference 无整词 york，hypothesis 无 → 不参与或 tp=0
    assert_eq!(entity.tp + entity.fn_ + entity.fp, 0);
}
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p bench-asr entity_ -- --nocapture`
Expected: FAIL

- [ ] **Step 3: 实现计数与评估签名**

```rust
pub fn evaluate_samples(
    samples: &[AsrSample],
    config: &AsrEvaluationConfig,
    entities: Option<&[String]>,
) -> Result<(Vec<AsrSampleResult>, EvaluationSummary), AsrError> {
    // 现有循环...
    // 汇总 SER 后：
    if let Some(list) = entities {
        if !list.is_empty() {
            let mut ref_all = String::new();
            let mut hyp_all = String::new();
            for sample in samples {
                let nr = normalize_text(&sample.reference, &config.normalization);
                let nh = normalize_text(&sample.hypothesis, &config.normalization);
                if !ref_all.is_empty() {
                    ref_all.push('\n');
                    hyp_all.push('\n');
                }
                ref_all.push_str(&nr);
                hyp_all.push_str(&nh);
            }
            summary.entity = Some(compute_entity_metrics(
                &ref_all,
                &hyp_all,
                list,
                config.language,
            ));
        }
    }
    Ok((results, summary))
}

fn count_entity_occurrences(text: &str, entity: &str, language: AsrLanguage) -> usize {
    if entity.is_empty() {
        return 0;
    }
    match language {
        AsrLanguage::English => text
            .split_whitespace()
            .filter(|token| *token == entity)
            .count(),
        AsrLanguage::Chinese => {
            // 不重叠子串计数
            let mut count = 0;
            let mut start = 0;
            while let Some(pos) = text[start..].find(entity) {
                count += 1;
                start += pos + entity.len();
            }
            count
        }
    }
}

fn compute_entity_metrics(
    reference_corpus: &str,
    hypothesis_corpus: &str,
    entities: &[String],
    language: AsrLanguage,
) -> EntityMetrics {
    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut fn_ = 0usize;
    let mut per_entity = Vec::new();
    for entity in entities {
        let key = match language {
            AsrLanguage::English => entity.to_lowercase(),
            AsrLanguage::Chinese => entity.clone(),
        };
        let rc = count_entity_occurrences(reference_corpus, &key, language);
        let hc = count_entity_occurrences(hypothesis_corpus, &key, language);
        if rc == 0 && hc == 0 {
            continue;
        }
        let t = rc.min(hc);
        let f_n = rc.saturating_sub(hc);
        let f_p = hc.saturating_sub(rc);
        tp += t;
        fn_ += f_n;
        fp += f_p;
        per_entity.push(EntityCount {
            entity: entity.clone(),
            reference_count: rc,
            hypothesis_count: hc,
            tp: t,
            fp: f_p,
            fn_: f_n,
        });
    }
    let precision = if tp + fp > 0 {
        Some(tp as f64 / (tp + fp) as f64)
    } else {
        None
    };
    let recall = if tp + fn_ > 0 {
        Some(tp as f64 / (tp + fn_) as f64)
    } else {
        None
    };
    let f1 = match (precision, recall) {
        (Some(p), Some(r)) if p + r > 0.0 => Some(2.0 * p * r / (p + r)),
        _ => None,
    };
    EntityMetrics {
        precision,
        recall,
        f1,
        tp,
        fp,
        fn_,
        per_entity,
    }
}
```

注意：英文语料已在 `normalize_text` 中 lowercase 时，entity key 用 `to_lowercase()` 与语料一致。

- [ ] **Step 4: 更新所有 `evaluate_samples` 调用为三参数**

至少：

- `crates/bench-cli/src/main.rs`
- `crates/bench-gui/src/main.rs`（或后续重写 workers）

临时传 `None` 直到 IO 接上实体文件。

- [ ] **Step 5: 测试通过**

Run: `cargo test -p bench-asr`
Expected: PASS

- [ ] **Step 6: Commit**

```powershell
git add crates/bench-asr/src/lib.rs crates/bench-cli/src/main.rs crates/bench-gui/src/main.rs
git commit -m "feat(asr): Entity Precision/Recall/F1"
```

---

### Task 4: bench-io 仅 TXT + 实体词典 + MT 动态 TXT

**Files:**
- Modify: `crates/bench-io/src/lib.rs`
- Modify: `crates/bench-io/Cargo.toml`（若可移除 `csv` 依赖则移除）

**Interfaces:**
- Produces:
  - `read_asr_txt_pair(ref, hyp) -> Vec<AsrSample>`（已有；id 改为从 1 起的十进制字符串 `"1".."n"`）
  - `read_entity_lexicon(path) -> Vec<String>` 去重保序，跳过空行
  - `read_mt_txt_set(source: Option<&Path>, reference: Option<&Path>, hypothesis: &Path) -> Vec<MtSample>`
  - 删除 `read_asr_csv` / `read_asr_jsonl` / `read_mt_csv` / `read_mt_jsonl` 及对应测试

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn 实体词典去重保序() {
    let path = temporary_path("txt");
    std::fs::write(&path, "北京\n上海\n北京\n\n华为\n").unwrap();
    let entities = read_entity_lexicon(&path).unwrap();
    assert_eq!(entities, vec!["北京", "上海", "华为"]);
    let _ = std::fs::remove_file(path);
}

#[test]
fn mt_txt_行数不一致报错() {
    let r = temporary_path("ref.txt");
    let h = temporary_path("hyp.txt");
    std::fs::write(&r, "a\nb\n").unwrap();
    std::fs::write(&h, "a\n").unwrap();
    let err = read_mt_txt_set(None, Some(&r), &h).unwrap_err();
    assert!(matches!(err, InputError::LineCountMismatch { .. }));
    let _ = std::fs::remove_file(r);
    let _ = std::fs::remove_file(h);
}

#[test]
fn asr_txt_id_从1开始() {
    let r = temporary_path("ref.txt");
    let h = temporary_path("hyp.txt");
    std::fs::write(&r, "甲\n乙\n").unwrap();
    std::fs::write(&h, "甲\n乙\n").unwrap();
    let samples = read_asr_txt_pair(&r, &h).unwrap();
    assert_eq!(samples[0].id, "1");
    assert_eq!(samples[1].id, "2");
    let _ = std::fs::remove_file(r);
    let _ = std::fs::remove_file(h);
}
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p bench-io`
Expected: FAIL（函数不存在/旧测）

- [ ] **Step 3: 实现并删除 CSV/JSONL**

```rust
pub fn read_entity_lexicon(path: &Path) -> Result<Vec<String>, InputError> {
    let lines = read_lines(path)?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in lines {
        let item = line.trim();
        if item.is_empty() {
            continue;
        }
        if seen.insert(item.to_owned()) {
            out.push(item.to_owned());
        }
    }
    Ok(out)
}

pub fn read_mt_txt_set(
    source: Option<&Path>,
    reference: Option<&Path>,
    hypothesis: &Path,
) -> Result<Vec<MtSample>, InputError> {
    let hyp = read_lines(hypothesis)?;
    let src = match source {
        Some(p) => Some(read_lines(p)?),
        None => None,
    };
    let refs = match reference {
        Some(p) => Some(read_lines(p)?),
        None => None,
    };
    if let Some(s) = &src {
        if s.len() != hyp.len() {
            return Err(InputError::LineCountMismatch {
                reference_lines: s.len(),
                hypothesis_lines: hyp.len(),
            });
        }
    }
    if let Some(r) = &refs {
        if r.len() != hyp.len() {
            return Err(InputError::LineCountMismatch {
                reference_lines: r.len(),
                hypothesis_lines: hyp.len(),
            });
        }
    }
    Ok(hyp
        .into_iter()
        .enumerate()
        .map(|(index, hypothesis)| MtSample {
            id: (index + 1).to_string(),
            source: src.as_ref().map(|lines| lines[index].clone()),
            references: refs
                .as_ref()
                .map(|lines| vec![lines[index].clone()])
                .unwrap_or_default(),
            hypothesis,
            metadata: BTreeMap::new(),
        })
        .collect())
}
```

`read_asr_txt_pair` 的 id 改为 `(index + 1).to_string()`。

删除 csv/jsonl 函数、相关 `InputError` 变体（若不再使用）与旧测试。

- [ ] **Step 4: 更新 CLI/GUI 引用（编译）**

去掉所有 `read_asr_csv` 等 import 与分支。

Run: `cargo test -p bench-io`
Expected: PASS

- [ ] **Step 5: Commit**

```powershell
git add crates/bench-io crates/bench-cli crates/bench-gui
git commit -m "feat(io): 仅 TXT 输入与实体词典/MT 多文件"
```

---

### Task 5: bench-report 去 CSV + ASR HTML 新版

**Files:**
- Modify: `crates/bench-report/src/lib.rs`
- Modify: `crates/bench-report/src/html.rs`
- Modify: `crates/bench-report/Cargo.toml`（可移除 csv 依赖）

**Interfaces:**
- Produces: `write_html` 展示 CER/WER 标签（从 config.language）、SER、Entity、总字/词数、总句数；整段对照只标 S/D/I
- Deletes: `write_csv`、`write_mt_csv`

- [ ] **Step 1: 删除 CSV API 并修编译**

删除 `write_csv` / `write_mt_csv` 及 `ReportError::Csv`；更新 CLI/GUI 引用。

- [ ] **Step 2: 重写 `html.rs` 的 ASR 报告**

要求：

- 卡片：错误率标签、SER、Entity F1、总字/词数、总句数、S/D/I  
- 对照区：每句两行「原文/识别」，span class：`sub` / `del` / `ins`，**correct 无 class 或无包装**  
- 样式色值对齐规格（靛蓝体系 + 红/橙/蓝错误）

伪结构：

```rust
// 对每个 sample.alignment：
// 原文行：Correct/Sub 显示 reference；Delete 显示 reference.del；Insert 不输出字符
// 识别行：Correct/Sub 显示 hypothesis；Insert 显示 hypothesis.ins；Delete 不输出字符
```

- [ ] **Step 3: 手工或单元级烟雾**

可选小测：`render` 包含 `SER` 与 `class="sub"` 字符串。

```rust
#[test]
fn html_包含_ser_与错误样式() {
    // 构造最小 EvaluationReport，assert render 含 "句错率" 与 "substitute"/约定 class
}
```

Run: `cargo test -p bench-report`
Expected: PASS

- [ ] **Step 4: Commit**

```powershell
git add crates/bench-report crates/bench-cli crates/bench-gui
git commit -m "feat(report): schemav2 HTML 对照并移除 CSV"
```

---

### Task 6: CLI 对齐新口径

**Files:**
- Modify: `crates/bench-cli/src/main.rs`

**Interfaces:**
- ASR：
  - `--reference` + `--hypothesis` 必填（或保留双路径，**删除 `--input` CSV/JSONL**）
  - `--language chinese|english`（默认 chinese）替代 `--unit`
  - `--entities <path>` 可选
  - `--format json|html`（删除 csv）
- MT：
  - `--source` / `--reference` / `--hypothesis` 按 metrics 校验
  - 删除 `--input` 单文件 CSV/JSONL
  - `--format json|html`

- [ ] **Step 1: 改 clap 定义并接线**

ASR 配置构造：

```rust
let language = match language_arg {
    LanguageArg::Chinese => AsrLanguage::Chinese,
    LanguageArg::English => AsrLanguage::English,
};
let config = AsrEvaluationConfig {
    language,
    unit: language.unit(),
    normalization: language.default_normalization(),
    // 若仍暴露 lowercase 等 flag，可覆盖 normalization 字段
    alignment: AlignmentConfig::default(),
};
let entities = match entities_path {
    Some(p) => Some(read_entity_lexicon(&p)?),
    None => None,
};
let (results, summary) = evaluate_samples(&samples, &config, entities.as_deref())?;
```

MT：`read_mt_txt_set(...)`，缺文件 `bail!` 中文错误。

- [ ] **Step 2: 本地跑样例**

```powershell
cargo run -p asrmtbench -- asr --reference samples/asr-reference.txt --hypothesis samples/asr-hypothesis.txt --language chinese --output report.html
```

Expected: 生成 HTML，无 panic。

- [ ] **Step 3: Commit**

```powershell
git add crates/bench-cli/src/main.rs
git commit -m "feat(cli): 语言/实体/TXT-only 与 html-json 输出"
```

---

### Task 7: GUI 脚手架 — 模块拆分 + 浅色靛蓝主题

**Files:**
- Create: `crates/bench-gui/src/theme.rs`
- Create: `crates/bench-gui/src/app.rs`
- Create: `crates/bench-gui/src/workers.rs`
- Create: `crates/bench-gui/src/widgets/mod.rs`
- Create: `crates/bench-gui/src/widgets/metric_card.rs`
- Create: `crates/bench-gui/src/widgets/path_row.rs`
- Create: `crates/bench-gui/src/views/mod.rs`
- Create: `crates/bench-gui/src/views/config.rs`
- Create: `crates/bench-gui/src/views/results.rs`
- Rewrite: `crates/bench-gui/src/main.rs`（仅入口）

**Interfaces:**
- `theme::apply(ctx)` 设置 Visuals/间距
- `WorkbenchApp` 状态字段：`task, language, paths..., output_dir, metrics..., running, results...`
- 默认窗口 `ViewportBuilder::default().with_inner_size([1280.0, 800.0])`

- [ ] **Step 1: 建立模块文件与 `mod` 声明**

`main.rs`：

```rust
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod theme;
mod views;
mod widgets;
mod workers;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "AsrMtBench",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            // configure_fonts 从旧 main 迁入 theme 或 fonts.rs
            Ok(Box::new(app::WorkbenchApp::default()))
        }),
    )
}
```

- [ ] **Step 2: 实现 theme token**

按规格颜色设置 `Visuals::light()` 覆写：`panel_fill=#FFFFFF`、`window_fill=#F1F5F9`、`override_text_color`、`widgets.inactive.bg_fill` 等；primary 按钮用 `#4F46E5`。

- [ ] **Step 3: `cargo run -p asrmtbench-gui` 能打开空壳**

Expected: 窗口 1280×800，浅色，左 30% 面板可显示占位 heading。

- [ ] **Step 4: Commit**

```powershell
git add crates/bench-gui
git commit -m "feat(gui): 模块化脚手架与浅色靛蓝主题"
```

---

### Task 8: GUI 配置区 + 运行 worker + 文件夹导出

**Files:**
- Modify: `crates/bench-gui/src/app.rs`
- Modify: `crates/bench-gui/src/views/config.rs`
- Modify: `crates/bench-gui/src/workers.rs`
- Modify: `crates/bench-gui/src/widgets/path_row.rs`

**Interfaces:**
- 输出：`output_dir: String`（空=默认 `reports`）
- `rfd::FileDialog::new().pick_folder()`
- worker：`run_asr` / `run_mt` 调用内核，写  
  `{dir}/asr-report-YYYYMMDD-HHMMSS.html`

- [ ] **Step 1: 配置 UI**

ASR：语言二选一芯片；ref/hyp/entities 文件浏览；输出文件夹按钮。  
MT：指标 checkbox；动态显示 source/ref/hyp；COMETKiwi 区块；输出文件夹。

左栏默认宽：

```rust
egui::SidePanel::left("config")
    .resizable(true)
    .default_width(380.0) // ~30% of 1280
    .min_width(260.0)
```

- [ ] **Step 2: worker 写报告逻辑**

```rust
fn default_reports_dir() -> PathBuf {
    PathBuf::from("reports")
}

fn resolve_output_dir(user: &str) -> PathBuf {
    let t = user.trim();
    if t.is_empty() {
        default_reports_dir()
    } else {
        PathBuf::from(t)
    }
}

fn timestamp_name(prefix: &str) -> String {
    // 本地时间 YYYYMMDD-HHMMSS；可用 chrono 或手工 format SystemTime
    format!("{prefix}-{date}-{time}.html")
}
```

创建目录：`std::fs::create_dir_all`。写 HTML 失败时仍 `AsrDone`，另附 warning 状态字符串。

ASR 调用：

```rust
let language = ...;
let config = AsrEvaluationConfig {
    language,
    unit: language.unit(),
    normalization: language.default_normalization(),
    alignment: Default::default(),
};
let entities = if entities_path.empty() { None } else { Some(read_entity_lexicon(...)?) };
let (results, summary) = evaluate_asr_samples(&samples, &config, entities.as_deref())?;
```

- [ ] **Step 3: 手工跑通**

```powershell
cargo run -p asrmtbench-gui
```

选择 `samples/asr-reference.txt` + `samples/asr-hypothesis.txt`，运行 → 状态栏出现绝对路径 HTML。

- [ ] **Step 4: Commit**

```powershell
git add crates/bench-gui
git commit -m "feat(gui): 配置区、后台评测与文件夹 HTML 导出"
```

---

### Task 9: GUI 结果区 — 五卡 + 整段只标错对照

**Files:**
- Modify: `crates/bench-gui/src/views/results.rs`
- Modify: `crates/bench-gui/src/widgets/metric_card.rs`
- Create: `crates/bench-gui/src/widgets/aligned_pairs.rs`（可选）

**Interfaces:**
- 五卡：CER/WER、SER、Entity F1、总字/词数、总句数  
- `aligned_pairs`：按 `alignment` 渲染双行 RichText / `LayoutJob`

- [ ] **Step 1: 指标卡**

```rust
// 伪代码
metric_card(ui, label, big_value, subtitle, accent_color);
```

Entity 无值显示 `—`。SER 副文案：`{error_sentences} 句有错`。

- [ ] **Step 2: 整段对照**

对每个 sample：

```text
原文  [units with colors]
识别  [units with colors]
──── separator
```

颜色：

- Substitute: `Color32::from_rgb(0xFE,0xCA,0xCA)` 底 / 字 `0xB9,0x1C,0x1C`  
- Delete: 橙底 + `underline` 或 strike（egui `RichText::strikethrough()`）  
- Insert: 蓝底 + underline  
- Correct: 默认色，**不加绿底**

- [ ] **Step 3: 切换任务清空结果**

在 `task` 变更时 `asr_results.clear(); mt_results.clear(); summaries=None`。

- [ ] **Step 4: 对照 mock 手工验收**

Checklist：无样本数卡、无句编号、无单句 CER、正确不着色、左约 30%。

- [ ] **Step 5: Commit**

```powershell
git add crates/bench-gui
git commit -m "feat(gui): 指标卡与整段只标错对照"
```

---

### Task 10: 样例数据与文档同步

**Files:**
- Create/Update: `samples/asr-reference.txt`, `samples/asr-hypothesis.txt`, `samples/entities.txt`
- Create: `samples/mt-source.txt`, `samples/mt-reference.txt`, `samples/mt-hypothesis.txt`（可用原 jsonl 内容拆行）
- Delete or stop referencing: `samples/asr.csv`, `samples/mt.jsonl`（删除文件并改文档）
- Modify: `docs/IMPLEMENTATION_PLAN.md`, `docs/USER_GUIDE.md`, `docs/RELEASE_ACCEPTANCE.md`, `CLAUDE.md`

- [ ] **Step 1: 样例**

`entities.txt`：

```text
北京
上海
华为
```

保证 asr 样例至少 3 行可演示 SER/Entity。

- [ ] **Step 2: 文档关键段落**

- IMPLEMENTATION_PLAN：ASR 指标列表、IO、导出、GUI 布局  
- USER_GUIDE：操作步骤  
- CLAUDE.md：常用命令改为 TXT + language；去掉 CSV  
- RELEASE_ACCEPTANCE：本轮验收勾选项  

- [ ] **Step 3: Commit**

```powershell
git add samples docs CLAUDE.md
git commit -m "docs: 同步 TXT-only 与新 ASR/GUI 口径"
```

---

### Task 11: 全量验证

**Files:** 无新代码（修 bug 除外）

- [ ] **Step 1: 测试与构建**

```powershell
cargo fmt --all
cargo test --workspace
cargo build --workspace --release
```

Expected: 全部 PASS。

- [ ] **Step 2: CLI 烟雾**

```powershell
cargo run -p asrmtbench -- asr --reference samples/asr-reference.txt --hypothesis samples/asr-hypothesis.txt --entities samples/entities.txt --language chinese --format html --output reports/cli-asr.html
cargo run -p asrmtbench -- mt --hypothesis samples/mt-hypothesis.txt --reference samples/mt-reference.txt --metrics bleu,chrf --format json --output reports/cli-mt.json
```

- [ ] **Step 3: GUI 烟雾**

按规格 §9.3 清单点一遍。

- [ ] **Step 4: 最终 commit（若有修复）**

```powershell
git add -A
git commit -m "fix: 发布前全量验证修复"
```

---

## Spec Coverage Checklist

| 规格条目 | Task |
|---|---|
| 方案 2 GUI 重写 | 7–9 |
| 浅色靛蓝 / 1280×800 / 左 30% | 7–8 |
| 语言驱动 CER/WER | 1, 3, 6, 8 |
| SER 定义 B | 2 |
| Entity P/R/F1 整库计数 | 3–4 |
| 五卡汇总 | 5, 9 |
| 整段只标错对照 | 5, 9 |
| 仅 TXT 输入 | 4, 6, 10 |
| MT 动态 TXT | 4, 6, 8 |
| 文件夹导出 / 默认 reports / 仅 HTML@GUI | 8 |
| CLI HTML/JSON | 5–6 |
| 删 CSV/JSONL | 4–6, 10 |
| schema v2 | 1 |
| 文档样例 | 10 |
| 测试与验收 | 2, 3, 4, 11 |

## Self-Review Notes

- 无 TBD；`evaluate_samples` 三参数签名在 Task 3 统一，调用点同步。  
- Delete/Insert 对位：HTML 与 GUI 均「对侧不输出字符」。  
- Entity 英文字段 `fn_` serde rename `"fn"` 全库一致。  
- 旧 GUI 单文件在 Task 7 起被模块替换，避免双实现残留。
