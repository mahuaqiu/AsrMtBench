use bench_core::{AlignmentOperation, EvaluationReport};

pub fn render(report: &EvaluationReport) -> String {
    let lang = report.config.language;
    let error_label = lang.error_rate_label();
    let units_label = lang.units_label();
    let mut html = String::from(
        r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>AsrMtBench ASR 评测报告</title><style>
body{font-family:system-ui,Segoe UI,sans-serif;color:#0F172A;background:#F1F5F9;margin:0}
main{max-width:1100px;margin:auto;padding:28px}
h1{color:#4F46E5;font-size:22px;margin:0 0 16px}
.cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(140px,1fr));gap:12px;margin-bottom:20px}
.card{background:#fff;border:1px solid #E2E8F0;border-radius:12px;padding:14px 16px;box-shadow:0 1px 3px rgba(15,23,42,.05)}
.card .label{color:#64748B;font-size:12px;font-weight:600}
.card .value{font-size:24px;font-weight:700;margin-top:6px;color:#4F46E5}
.card .sub{color:#94A3B8;font-size:11px;margin-top:4px}
.card.ser .value{color:#0EA5E9}
.card.entity .value{color:#7C3AED}
.card.neutral .value{color:#0F172A}
.pair-block{background:#fff;border:1px solid #E2E8F0;border-radius:12px;padding:16px 18px}
.pair{margin-bottom:14px;font-family:Consolas,Segoe UI,monospace}
.pair-row{display:grid;grid-template-columns:52px 1fr;gap:8px;margin-bottom:2px}
.pair-label{color:#94A3B8;font-size:11px;padding-top:4px}
.pair-text{font-size:15px;line-height:1.85;color:#0F172A}
.sep{height:1px;background:#F1F5F9;margin:4px 0 14px}
.sub{background:#FECACA;color:#B91C1C;border-radius:3px;padding:0 1px;font-weight:700}
.del{background:#FED7AA;color:#9A3412;text-decoration:line-through;border-radius:3px;padding:0 1px}
.ins{background:#BFDBFE;color:#1E40AF;text-decoration:underline;border-radius:3px;padding:0 1px;font-weight:600}
.hint{color:#94A3B8;font-size:12px;margin-bottom:12px}
</style></head><body><main>"#,
    );

    html.push_str("<h1>AsrMtBench ASR 评测报告</h1>");
    html.push_str("<section class=\"cards\">");
    card(
        &mut html,
        error_label,
        &format_rate(report.summary.error_rate),
        &format!(
            "S{} D{} I{}",
            report.summary.substitutions, report.summary.deletions, report.summary.insertions
        ),
        "",
    );
    card(
        &mut html,
        "句错率 SER",
        &format_rate(report.summary.sentence_error_rate),
        &format!("{} 句有错", report.summary.error_sentences),
        "ser",
    );
    let (entity_value, entity_sub) = match &report.summary.entity {
        Some(e) => (
            e.f1.map(|v| format!("{v:.3}"))
                .unwrap_or_else(|| "—".to_owned()),
            format!(
                "P {} · R {}",
                e.precision
                    .map(|v| format!("{v:.2}"))
                    .unwrap_or_else(|| "—".to_owned()),
                e.recall
                    .map(|v| format!("{v:.2}"))
                    .unwrap_or_else(|| "—".to_owned())
            ),
        ),
        None => ("—".to_owned(), "未提供实体词典".to_owned()),
    };
    card(&mut html, "Entity F1", &entity_value, &entity_sub, "entity");
    card(
        &mut html,
        units_label,
        &report.summary.total_reference_units.to_string(),
        "标准侧参考单位",
        "neutral",
    );
    card(
        &mut html,
        "总句数",
        &report.summary.total_samples.to_string(),
        "行对齐样本",
        "neutral",
    );
    html.push_str("</section>");

    html.push_str(
        "<div class=\"pair-block\"><div class=\"hint\">整段对照 · 上原文 · 下识别 · 仅标错误</div>",
    );
    for (index, sample) in report.samples.iter().enumerate() {
        if index > 0 {
            html.push_str("<div class=\"sep\"></div>");
        }
        let (ref_html, hyp_html) = render_pair_lines(sample);
        html.push_str("<div class=\"pair\">");
        html.push_str(&format!(
            "<div class=\"pair-row\"><div class=\"pair-label\">原文</div><div class=\"pair-text\">{ref_html}</div></div>"
        ));
        html.push_str(&format!(
            "<div class=\"pair-row\"><div class=\"pair-label\">识别</div><div class=\"pair-text\">{hyp_html}</div></div>"
        ));
        html.push_str("</div>");
    }
    html.push_str("</div></main></body></html>");
    html
}

fn card(html: &mut String, label: &str, value: &str, sub: &str, class: &str) {
    let class_attr = if class.is_empty() {
        "card".to_owned()
    } else {
        format!("card {class}")
    };
    html.push_str(&format!(
        "<div class=\"{class_attr}\"><div class=\"label\">{}</div><div class=\"value\">{}</div><div class=\"sub\">{}</div></div>",
        escape(label),
        escape(value),
        escape(sub)
    ));
}

fn render_pair_lines(sample: &bench_core::AsrSampleResult) -> (String, String) {
    let mut ref_line = String::new();
    let mut hyp_line = String::new();
    for cell in &sample.alignment {
        match &cell.operation {
            AlignmentOperation::Correct {
                reference,
                hypothesis,
            } => {
                ref_line.push_str(&escape(reference));
                hyp_line.push_str(&escape(hypothesis));
            }
            AlignmentOperation::Substitute {
                reference,
                hypothesis,
            } => {
                ref_line.push_str(&format!("<span class=\"sub\">{}</span>", escape(reference)));
                hyp_line.push_str(&format!(
                    "<span class=\"sub\">{}</span>",
                    escape(hypothesis)
                ));
            }
            AlignmentOperation::Delete { reference } => {
                ref_line.push_str(&format!("<span class=\"del\">{}</span>", escape(reference)));
            }
            AlignmentOperation::Insert { hypothesis } => {
                hyp_line.push_str(&format!(
                    "<span class=\"ins\">{}</span>",
                    escape(hypothesis)
                ));
            }
        }
    }
    (ref_line, hyp_line)
}

fn format_rate(value: Option<f64>) -> String {
    value
        .map(|value| format!("{:.2}%", value * 100.0))
        .unwrap_or_else(|| "N/A".to_owned())
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_core::{
        AlignmentCell, AlignmentConfig, AlignmentOperation, AsrEvaluationConfig, AsrLanguage,
        AsrSampleResult, AsrUnit, EvaluationSummary, NormalizationConfig, REPORT_SCHEMA_VERSION,
        RunMetadata,
    };
    use std::collections::BTreeMap;

    #[test]
    fn html_包含_ser_与错误样式与总量卡() {
        let report = EvaluationReport {
            schema_version: REPORT_SCHEMA_VERSION.to_owned(),
            run: RunMetadata {
                application: "test".into(),
                application_version: "0".into(),
                generated_at_unix_seconds: 0,
                platform: "test".into(),
            },
            config: AsrEvaluationConfig {
                language: AsrLanguage::Chinese,
                unit: AsrUnit::Character,
                normalization: NormalizationConfig::default(),
                alignment: AlignmentConfig::default(),
            },
            summary: EvaluationSummary {
                total_samples: 1,
                valid_samples: 1,
                total_reference_units: 2,
                total_hypothesis_units: 2,
                correct: 1,
                substitutions: 1,
                deletions: 0,
                insertions: 0,
                error_rate: Some(0.5),
                error_sentences: 1,
                sentence_error_rate: Some(1.0),
                entity: None,
            },
            samples: vec![AsrSampleResult {
                id: "1".into(),
                reference: "华为".into(),
                hypothesis: "华未".into(),
                normalized_reference: "华为".into(),
                normalized_hypothesis: "华未".into(),
                reference_units: 2,
                hypothesis_units: 2,
                correct: 1,
                substitutions: 1,
                deletions: 0,
                insertions: 0,
                error_rate: Some(0.5),
                alignment: vec![
                    AlignmentCell {
                        operation: AlignmentOperation::Correct {
                            reference: "华".into(),
                            hypothesis: "华".into(),
                        },
                    },
                    AlignmentCell {
                        operation: AlignmentOperation::Substitute {
                            reference: "为".into(),
                            hypothesis: "未".into(),
                        },
                    },
                ],
                metadata: BTreeMap::new(),
            }],
            diagnostics: vec![],
        };
        let out = render(&report);
        assert!(out.contains("句错率 SER"));
        assert!(out.contains("总字数"));
        assert!(out.contains("总句数"));
        assert!(out.contains("class=\"sub\""));
        assert!(!out.contains("样本数"));
    }
}
