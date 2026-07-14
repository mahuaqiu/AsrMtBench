use bench_core::{AlignmentOperation, EvaluationReport};

pub fn render(report: &EvaluationReport) -> String {
    let mut html = String::from(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>AsrMtBench 评测报告</title><style>body{font-family:system-ui,sans-serif;color:#17212b;background:#f5f7f8;margin:0}main{max-width:1400px;margin:auto;padding:32px}.cards{display:flex;gap:12px;flex-wrap:wrap}.card{background:#fff;border:1px solid #dbe2e7;border-radius:6px;padding:16px;min-width:120px}.card span,.card strong{display:block}.card strong{font-size:24px;margin-top:8px}.table-wrap{overflow-x:auto;background:#fff;border:1px solid #dbe2e7;border-radius:6px;margin-top:16px}table{width:100%;min-width:800px;border-collapse:collapse}th,td{padding:10px 12px;border-bottom:1px solid #edf0f2;text-align:left;vertical-align:top}.alignment{line-height:2}.alignment span{display:inline-block;padding:1px 5px;border-radius:3px;margin:1px}.correct{background:#e6f4ea;color:#196b35}.substitute{background:#fde7e7;color:#a32626}.delete{background:#eceff1;color:#53616c;text-decoration:line-through}.insert{background:#fff1c7;color:#805b00}</style></head><body><main>",
    );
    html.push_str("<h1>AsrMtBench ASR 评测报告</h1>");
    html.push_str(&format!(
        "<p>错误率：{}</p>",
        format_rate(report.summary.error_rate)
    ));
    html.push_str("<section class=\"cards\">");
    card(
        &mut html,
        "样本数",
        &report.summary.total_samples.to_string(),
    );
    card(
        &mut html,
        "替换 S",
        &report.summary.substitutions.to_string(),
    );
    card(&mut html, "删除 D", &report.summary.deletions.to_string());
    card(&mut html, "插入 I", &report.summary.insertions.to_string());
    html.push_str("</section><h2>逐句结果</h2><div class=\"table-wrap\"><table><thead><tr><th>ID</th><th>错误率</th><th>C</th><th>S</th><th>D</th><th>I</th><th>对齐</th></tr></thead><tbody>");
    for sample in &report.samples {
        html.push_str(&format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"alignment\">{}</td></tr>", escape(&sample.id), format_rate(sample.error_rate), sample.correct, sample.substitutions, sample.deletions, sample.insertions, alignment(sample)));
    }
    html.push_str("</tbody></table></div></main></body></html>");
    html
}

fn card(html: &mut String, label: &str, value: &str) {
    html.push_str(&format!(
        "<div class=\"card\"><span>{}</span><strong>{}</strong></div>",
        escape(label),
        escape(value)
    ));
}

fn alignment(sample: &bench_core::AsrSampleResult) -> String {
    sample
        .alignment
        .iter()
        .map(|cell| match &cell.operation {
            AlignmentOperation::Correct { reference, .. } => {
                format!("<span class=\"correct\">C:{}</span>", escape(reference))
            }
            AlignmentOperation::Substitute {
                reference,
                hypothesis,
            } => format!(
                "<span class=\"substitute\">S:{}→{}</span>",
                escape(reference),
                escape(hypothesis)
            ),
            AlignmentOperation::Delete { reference } => {
                format!("<span class=\"delete\">D:{}</span>", escape(reference))
            }
            AlignmentOperation::Insert { hypothesis } => {
                format!("<span class=\"insert\">I:{}</span>", escape(hypothesis))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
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
