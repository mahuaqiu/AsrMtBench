use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const REPORT_SCHEMA_VERSION: &str = "1";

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
    pub unit: AsrUnit,
    pub normalization: NormalizationConfig,
    pub alignment: AlignmentConfig,
}

impl Default for AsrEvaluationConfig {
    fn default() -> Self {
        Self {
            unit: AsrUnit::Character,
            normalization: NormalizationConfig::default(),
            alignment: AlignmentConfig::default(),
        }
    }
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
