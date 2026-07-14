use std::{fs::File, io::Write, path::Path};

use bench_core::{AlignmentOperation, EvaluationReport};
use thiserror::Error;

mod html;

#[derive(Debug, Error)]
pub enum ReportError {
    #[error("无法创建报告文件 {path}: {source}")]
    Create {
        path: String,
        source: std::io::Error,
    },
    #[error("写入报告文件 {path} 失败: {source}")]
    Write {
        path: String,
        source: std::io::Error,
    },
    #[error("序列化 JSON 报告失败: {0}")]
    Json(#[from] serde_json::Error),
    #[error("写入 CSV 报告失败: {0}")]
    Csv(#[from] csv::Error),
}

pub fn write_json(report: &EvaluationReport, path: &Path) -> Result<(), ReportError> {
    let content = serde_json::to_string_pretty(report)?;
    write_text(path, &content)
}

pub fn write_html(report: &EvaluationReport, path: &Path) -> Result<(), ReportError> {
    write_text(path, &html::render(report))
}

pub fn write_csv(report: &EvaluationReport, path: &Path) -> Result<(), ReportError> {
    let file = File::create(path).map_err(|source| ReportError::Create {
        path: path.display().to_string(),
        source,
    })?;
    let mut writer = csv::Writer::from_writer(file);
    writer.write_record([
        "id",
        "reference",
        "hypothesis",
        "normalized_reference",
        "normalized_hypothesis",
        "reference_units",
        "hypothesis_units",
        "correct",
        "substitutions",
        "deletions",
        "insertions",
        "error_rate",
        "alignment",
    ])?;
    for sample in &report.samples {
        let reference_units = sample.reference_units.to_string();
        let hypothesis_units = sample.hypothesis_units.to_string();
        let correct = sample.correct.to_string();
        let substitutions = sample.substitutions.to_string();
        let deletions = sample.deletions.to_string();
        let insertions = sample.insertions.to_string();
        let error_rate = sample
            .error_rate
            .map(|value| value.to_string())
            .unwrap_or_default();
        let alignment = alignment_text(sample);
        writer.write_record([
            sample.id.as_str(),
            sample.reference.as_str(),
            sample.hypothesis.as_str(),
            sample.normalized_reference.as_str(),
            sample.normalized_hypothesis.as_str(),
            &reference_units,
            &hypothesis_units,
            &correct,
            &substitutions,
            &deletions,
            &insertions,
            &error_rate,
            &alignment,
        ])?;
    }
    writer.flush().map_err(|source| ReportError::Write {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}

fn write_text(path: &Path, content: &str) -> Result<(), ReportError> {
    let mut file = File::create(path).map_err(|source| ReportError::Create {
        path: path.display().to_string(),
        source,
    })?;
    file.write_all(content.as_bytes())
        .map_err(|source| ReportError::Write {
            path: path.display().to_string(),
            source,
        })
}

fn alignment_text(sample: &bench_core::AsrSampleResult) -> String {
    sample
        .alignment
        .iter()
        .map(|cell| match &cell.operation {
            AlignmentOperation::Correct { reference, .. } => format!("C:{reference}"),
            AlignmentOperation::Substitute {
                reference,
                hypothesis,
            } => format!("S:{reference}->{hypothesis}"),
            AlignmentOperation::Delete { reference } => format!("D:{reference}"),
            AlignmentOperation::Insert { hypothesis } => format!("I:{hypothesis}"),
        })
        .collect::<Vec<_>>()
        .join(" | ")
}
