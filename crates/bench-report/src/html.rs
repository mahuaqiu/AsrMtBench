use bench_core::{AlignmentOperation, EvaluationReport};

pub fn render(report: &EvaluationReport) -> String {
    let lang = report.config.language;
    let error_label = lang.error_rate_label();
    let units_label = lang.units_label();
    let mut html = String::from(
        r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>AsrMtBench ASR 评测报告</title><style>
:root{
  --bg:#F1F5F9;--panel:#FFFFFF;--border:#E2E8F0;--text:#0F172A;--muted:#64748B;--sub:#94A3B8;
  --primary:#4F46E5;--ser:#0EA5E9;--entity:#7C3AED;
  --sub-bg:#FECACA;--sub-fg:#B91C1C;--del-bg:#FED7AA;--del-fg:#9A3412;--ins-bg:#BFDBFE;--ins-fg:#1E40AF;
}
*{box-sizing:border-box}
body{font-family:system-ui,"Segoe UI","Microsoft YaHei",sans-serif;color:var(--text);background:var(--bg);margin:0;line-height:1.5}
main{max-width:1100px;margin:auto;padding:28px 24px 40px}
header.hero{display:flex;align-items:flex-end;justify-content:space-between;gap:16px;margin-bottom:20px}
h1{color:var(--primary);font-size:22px;margin:0;font-weight:700}
.meta{color:var(--muted);font-size:12px}
.cards{display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:12px;margin-bottom:18px}
@media (max-width:900px){.cards{grid-template-columns:repeat(2,minmax(0,1fr))}}
.card{background:var(--panel);border:1px solid var(--border);border-radius:12px;padding:14px 16px;box-shadow:0 1px 3px rgba(15,23,42,.05)}
.card .label{color:var(--muted);font-size:12px;font-weight:600}
.card .value{font-size:24px;font-weight:700;margin-top:6px;color:var(--primary);word-break:break-all}
.card .sub{color:var(--sub);font-size:11px;margin-top:6px;line-height:1.4}
.card.ser .value{color:var(--ser)}
.card.entity .value{color:var(--entity)}
.card.entity.empty .value{color:var(--muted)}
.card.neutral .value{color:var(--text)}
.legend{display:flex;flex-wrap:wrap;gap:10px;margin:0 0 14px}
.legend-item{display:flex;align-items:center;gap:8px;background:var(--panel);border:1px solid var(--border);border-radius:8px;padding:8px 12px;font-size:12px;color:var(--muted)}
.chip{display:inline-block;padding:2px 8px;border-radius:4px;font-weight:700;font-size:11px}
.chip.sub{background:var(--sub-bg);color:#991B1B}
.chip.del{background:var(--del-bg);color:var(--del-fg)}
.chip.ins{background:var(--ins-bg);color:var(--ins-fg)}
.pair-block{background:var(--panel);border:1px solid var(--border);border-radius:12px;padding:16px 18px;box-shadow:0 1px 3px rgba(15,23,42,.04)}
.pair-head{display:flex;justify-content:space-between;align-items:center;gap:12px;margin-bottom:14px}
.pair-title{font-weight:700;color:#334155;font-size:14px}
.pair-hint{color:var(--sub);font-size:11px}
.pair{margin-bottom:0;font-family:Consolas,"Segoe UI","Microsoft YaHei",monospace}
.pair-row{display:grid;grid-template-columns:52px 1fr;gap:8px;margin-bottom:2px}
.pair-label{color:var(--sub);font-size:11px;padding-top:4px}
.pair-text{font-size:15px;line-height:1.85;color:var(--text);word-break:break-word}
.sep{height:1px;background:#F1F5F9;margin:12px 0}
.mark.sub{background:var(--sub-bg);color:var(--sub-fg);border-radius:3px;padding:0 1px;font-weight:700}
.mark.del{background:var(--del-bg);color:var(--del-fg);text-decoration:line-through;border-radius:3px;padding:0 1px}
.mark.ins{background:var(--ins-bg);color:var(--ins-fg);text-decoration:underline;border-radius:3px;padding:0 1px;font-weight:600}
footer.note{margin-top:16px;color:var(--muted);font-size:12px}
</style></head><body><main>"#,
    );

    html.push_str("<header class=\"hero\"><div><h1>AsrMtBench ASR 评测报告</h1>");
    html.push_str(&format!(
        "<div class=\"meta\">{} · 应用 {} · 平台 {}</div></div></header>",
        escape(&report.run.application),
        escape(&report.run.application_version),
        escape(&report.run.platform)
    ));

    html.push_str("<section class=\"cards\">");
    card(
        &mut html,
        error_label,
        &format_rate(report.summary.error_rate),
        &format!(
            "替换 {} · 漏识 {} · 多识 {}",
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
    let (entity_value, entity_sub, entity_class) = match &report.summary.entity {
        Some(e) => (
            e.f1.map(|v| format!("{v:.3}"))
                .unwrap_or_else(|| "—".to_owned()),
            format!(
                "精确率 {} · 召回率 {}",
                e.precision
                    .map(|v| format!("{v:.2}"))
                    .unwrap_or_else(|| "—".to_owned()),
                e.recall
                    .map(|v| format!("{v:.2}"))
                    .unwrap_or_else(|| "—".to_owned())
            ),
            "entity",
        ),
        None => ("—".to_owned(), "未提供实体词典".to_owned(), "entity empty"),
    };
    card(
        &mut html,
        "Entity F1",
        &entity_value,
        &entity_sub,
        entity_class,
    );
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
        r#"<div class="legend">
<div class="legend-item"><span class="chip sub">替换</span>红底 / 红字</div>
<div class="legend-item"><span class="chip del">漏识</span>橙底删除线（仅在原文行）</div>
<div class="legend-item"><span class="chip ins">多识</span>蓝底下划线（仅在识别行）</div>
<div class="legend-item">正确：不着色</div>
</div>"#,
    );

    html.push_str(
        r#"<div class="pair-block"><div class="pair-head"><div class="pair-title">整段对照</div><div class="pair-hint">上原文 · 下识别 · 仅标错误 · 一句接一句</div></div>"#,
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
    html.push_str("</div>");
    html.push_str(
        "<footer class=\"note\">正确不着色 · 无句号编号 · 无单句 CER · 无替换说明 · 仅用浅分隔线区分句子</footer>",
    );
    html.push_str("</main></body></html>");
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
                ref_line.push_str(&format!(
                    "<span class=\"mark sub\">{}</span>",
                    escape(reference)
                ));
                hyp_line.push_str(&format!(
                    "<span class=\"mark sub\">{}</span>",
                    escape(hypothesis)
                ));
            }
            AlignmentOperation::Delete { reference } => {
                ref_line.push_str(&format!(
                    "<span class=\"mark del\">{}</span>",
                    escape(reference)
                ));
            }
            AlignmentOperation::Insert { hypothesis } => {
                hyp_line.push_str(&format!(
                    "<span class=\"mark ins\">{}</span>",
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
        assert!(out.contains("替换 1 · 漏识 0 · 多识 0"));
        assert!(out.contains("class=\"mark sub\""));
        assert!(out.contains("entity empty"));
        assert!(!out.contains("样本数"));
        assert!(!out.contains("S1 D0 I0"));
    }
}
