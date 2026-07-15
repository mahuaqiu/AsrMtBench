use std::{fs::File, io::Write, path::Path};

use bench_core::{EvaluationReport, MtEvaluationReport};
use thiserror::Error;

mod html;
mod mt_html;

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
}

pub fn write_json(report: &EvaluationReport, path: &Path) -> Result<(), ReportError> {
    let content = serde_json::to_string_pretty(report)?;
    write_text(path, &content)
}

pub fn write_html(report: &EvaluationReport, path: &Path) -> Result<(), ReportError> {
    write_text(path, &html::render(report))
}

pub fn write_mt_json(report: &MtEvaluationReport, path: &Path) -> Result<(), ReportError> {
    let content = serde_json::to_string_pretty(report)?;
    write_text(path, &content)
}

pub fn write_mt_html(report: &MtEvaluationReport, path: &Path) -> Result<(), ReportError> {
    write_text(path, &mt_html::render(report))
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
