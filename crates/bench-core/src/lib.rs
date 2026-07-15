use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const REPORT_SCHEMA_VERSION: &str = "2";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AsrSample {
    pub id: String,
    pub reference: String,
    pub hypothesis: String,
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum AsrUnit {
    Word,
    Character,
    Grapheme,
}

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum UnicodeNormalizationForm {
    None,
    Nfc,
    Nfkc,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NormalizationConfig {
    pub unicode: UnicodeNormalizationForm,
    pub lowercase: bool,
    pub trim: bool,
    pub collapse_whitespace: bool,
    pub remove_punctuation: bool,
    pub ignore_spaces: bool,
}

impl Default for NormalizationConfig {
    fn default() -> Self {
        Self {
            unicode: UnicodeNormalizationForm::Nfc,
            lowercase: false,
            trim: true,
            collapse_whitespace: true,
            remove_punctuation: false,
            ignore_spaces: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlignmentConfig {
    pub max_cells: usize,
}

impl Default for AlignmentConfig {
    fn default() -> Self {
        Self {
            max_cells: 2_000_000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum AlignmentOperation {
    Correct {
        reference: String,
        hypothesis: String,
    },
    Substitute {
        reference: String,
        hypothesis: String,
    },
    Delete {
        reference: String,
    },
    Insert {
        hypothesis: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlignmentCell {
    pub operation: AlignmentOperation,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AsrSampleResult {
    pub id: String,
    pub reference: String,
    pub hypothesis: String,
    pub normalized_reference: String,
    pub normalized_hypothesis: String,
    pub reference_units: usize,
    pub hypothesis_units: usize,
    pub correct: usize,
    pub substitutions: usize,
    pub deletions: usize,
    pub insertions: usize,
    pub error_rate: Option<f64>,
    pub alignment: Vec<AlignmentCell>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: DiagnosticSeverity,
    pub sample_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunMetadata {
    pub application: String,
    pub application_version: String,
    pub generated_at_unix_seconds: u64,
    pub platform: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EvaluationReport {
    pub schema_version: String,
    pub run: RunMetadata,
    pub config: AsrEvaluationConfig,
    pub summary: EvaluationSummary,
    pub samples: Vec<AsrSampleResult>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MtSample {
    pub id: String,
    pub source: Option<String>,
    #[serde(default)]
    pub references: Vec<String>,
    pub hypothesis: String,
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum BleuTokenizer {
    None,
    ThirteenA,
    Zh,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum BleuSmoothing {
    None,
    Exp,
    Floor,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BleuConfig {
    pub tokenizer: BleuTokenizer,
    pub smoothing: BleuSmoothing,
    pub max_order: usize,
    pub effective_order: bool,
    pub lowercase: bool,
    pub compatibility: String,
}

impl Default for BleuConfig {
    fn default() -> Self {
        Self {
            tokenizer: BleuTokenizer::None,
            smoothing: BleuSmoothing::Exp,
            max_order: 4,
            effective_order: false,
            lowercase: false,
            compatibility: "sacrebleu-2.x-compatible".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChrfConfig {
    pub char_order: usize,
    pub word_order: usize,
    pub beta: f64,
    pub include_whitespace: bool,
    pub lowercase: bool,
    pub compatibility: String,
}

impl Default for ChrfConfig {
    fn default() -> Self {
        Self {
            char_order: 6,
            word_order: 0,
            beta: 2.0,
            include_whitespace: false,
            lowercase: false,
            compatibility: "sacrebleu-2.x-compatible".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CometKiwiConfig {
    pub model_dir: String,
    pub runtime_executable: String,
    pub expected_runtime_version: Option<String>,
    pub startup_timeout_ms: u64,
    pub batch_timeout_ms: u64,
    pub license_acknowledged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MtEvaluationConfig {
    pub bleu: Option<BleuConfig>,
    pub chrf: Option<ChrfConfig>,
    pub chrfpp: Option<ChrfConfig>,
    #[serde(default)]
    pub cometkiwi: Option<CometKiwiConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MtSampleResult {
    pub id: String,
    pub source: Option<String>,
    pub references: Vec<String>,
    pub hypothesis: String,
    pub bleu: Option<f64>,
    pub chrf: Option<f64>,
    pub chrfpp: Option<f64>,
    pub metadata: BTreeMap<String, String>,
    #[serde(default)]
    pub cometkiwi: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MtEvaluationSummary {
    pub total_samples: usize,
    pub valid_samples: usize,
    pub bleu: Option<f64>,
    pub chrf: Option<f64>,
    pub chrfpp: Option<f64>,
    #[serde(default)]
    pub cometkiwi: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MtEvaluationReport {
    pub schema_version: String,
    pub run: RunMetadata,
    pub config: MtEvaluationConfig,
    pub summary: MtEvaluationSummary,
    pub samples: Vec<MtSampleResult>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SemanticSample {
    pub id: String,
    pub source: String,
    pub hypothesis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SemanticScore {
    pub id: String,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MetricMetadata {
    pub name: String,
    pub version: String,
    pub model_revision: Option<String>,
    pub model_hash: Option<String>,
    pub license: Option<String>,
    pub validated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ValidationSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ValidationIssue {
    pub severity: ValidationSeverity,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ValidationReport {
    pub valid: bool,
    pub issues: Vec<ValidationIssue>,
    pub files: Vec<String>,
}
