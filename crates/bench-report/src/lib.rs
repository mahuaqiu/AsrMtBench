use std::{fs::File, io::Write, path::Path};

use bench_core::{AlignmentOperation, EvaluationReport, MtEvaluationReport};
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

pub fn write_mt_json(report: &MtEvaluationReport, path: &Path) -> Result<(), ReportError> {
    let content = serde_json::to_string_pretty(report)?;
    write_text(path, &content)
}

pub fn write_mt_csv(report: &MtEvaluationReport, path: &Path) -> Result<(), ReportError> {
    let file = File::create(path).map_err(|source| ReportError::Create {
        path: path.display().to_string(),
        source,
    })?;
    let mut writer = csv::Writer::from_writer(file);
    writer.write_record([
        "id",
        "source",
        "references",
        "hypothesis",
        "bleu",
        "chrf",
        "chrfpp",
    ])?;
    for sample in &report.samples {
        writer.write_record([
            sample.id.as_str(),
            sample.source.as_deref().unwrap_or_default(),
            &sample.references.join(" || "),
            sample.hypothesis.as_str(),
            &format_optional(sample.bleu),
            &format_optional(sample.chrf),
            &format_optional(sample.chrfpp),
        ])?;
    }
    writer.flush().map_err(|source| ReportError::Write {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}

pub fn write_mt_html(report: &MtEvaluationReport, path: &Path) -> Result<(), ReportError> {
    let mut html = String::from(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>AsrMtBench MT 评测报告</title><style>body{font-family:system-ui,sans-serif;color:#17212b;background:#f5f7f8;margin:0}main{max-width:1400px;margin:auto;padding:32px}.cards{display:flex;gap:12px;flex-wrap:wrap}.card{background:#fff;border:1px solid #dbe2e7;border-radius:6px;padding:16px;min-width:140px}.card span,.card strong{display:block}.card strong{font-size:24px;margin-top:8px}.table-wrap{overflow-x:auto;background:#fff;border:1px solid #dbe2e7;border-radius:6px;margin-top:16px}table{width:100%;min-width:900px;border-collapse:collapse}th,td{padding:10px 12px;border-bottom:1px solid #edf0f2;text-align:left;vertical-align:top;white-space:pre-wrap}</style></head><body><main>",
    );
    html.push_str("<h1>AsrMtBench MT 评测报告</h1><section class=\"cards\">");
    mt_card(&mut html, "BLEU", report.summary.bleu);
    mt_card(&mut html, "chrF", report.summary.chrf);
    mt_card(&mut html, "chrF++", report.summary.chrfpp);
    mt_card(&mut html, "COMETKiwi", report.summary.cometkiwi);
    html.push_str("</section><h2>逐句结果</h2><div class=\"table-wrap\"><table><thead><tr><th>ID</th><th>源文</th><th>标准译文</th><th>待评译文</th><th>BLEU</th><th>chrF</th><th>chrF++</th><th>COMETKiwi</th></tr></thead><tbody>");
    for sample in &report.samples {
        html.push_str(&format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>", escape_mt(sample.id.as_str()), escape_mt(sample.source.as_deref().unwrap_or_default()), escape_mt(sample.references.join(" || ").as_str()), escape_mt(sample.hypothesis.as_str()), escape_mt(format_optional(sample.bleu).as_str()), escape_mt(format_optional(sample.chrf).as_str()), escape_mt(format_optional(sample.chrfpp).as_str()), escape_mt(format_optional(sample.cometkiwi).as_str())));
    }
    html.push_str("</tbody></table></div></main></body></html>");
    write_text(path, &html)
}

fn mt_card(html: &mut String, label: &str, value: Option<f64>) {
    html.push_str(&format!(
        "<div class=\"card\"><span>{}</span><strong>{}</strong></div>",
        escape_mt(label),
        escape_mt(format_optional(value).as_str())
    ));
}

fn escape_mt(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn format_optional(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.4}"))
        .unwrap_or_else(|| "N/A".to_owned())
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
