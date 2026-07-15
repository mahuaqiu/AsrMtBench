use bench_core::MtEvaluationReport;

/// MT HTML：风格与 ASR 报告对齐（卡片 + 整段对照），不展示 chrF。
pub fn render(report: &MtEvaluationReport) -> String {
    let mut html = String::from(
        r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>AsrMtBench MT 评测报告</title><style>
:root{
  --bg:#F1F5F9;--panel:#FFFFFF;--border:#E2E8F0;--text:#0F172A;--muted:#64748B;--sub:#94A3B8;
  --primary:#4F46E5;--ser:#0EA5E9;--entity:#7C3AED;
}
*{box-sizing:border-box}
body{font-family:system-ui,"Segoe UI","Microsoft YaHei",sans-serif;color:var(--text);background:var(--bg);margin:0;line-height:1.5}
main{max-width:1100px;margin:auto;padding:28px 24px 40px}
header.hero{margin-bottom:20px}
h1{color:var(--primary);font-size:22px;margin:0;font-weight:700}
.cards{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px;margin-bottom:18px}
@media (max-width:900px){.cards{grid-template-columns:repeat(2,minmax(0,1fr))}}
.card{background:var(--panel);border:1px solid var(--border);border-radius:12px;padding:14px 16px;box-shadow:0 1px 3px rgba(15,23,42,.05)}
.card .label{color:var(--muted);font-size:12px;font-weight:600}
.card .value{font-size:24px;font-weight:700;margin-top:6px;color:var(--primary);word-break:break-all}
.card .sub{color:var(--sub);font-size:11px;margin-top:6px;line-height:1.4}
.card.ser .value{color:var(--ser)}
.card.entity .value{color:var(--entity)}
.card.neutral .value{color:var(--text)}
.card.na .value{color:var(--muted)}
.pair-block{background:var(--panel);border:1px solid var(--border);border-radius:12px;padding:16px 18px;box-shadow:0 1px 3px rgba(15,23,42,.04)}
.pair-head{display:flex;justify-content:space-between;align-items:center;gap:12px;margin-bottom:14px}
.pair-title{font-weight:700;color:#334155;font-size:14px}
.pair-hint{color:var(--sub);font-size:11px}
.pair{margin-bottom:0;font-family:Consolas,"Segoe UI","Microsoft YaHei",monospace}
.pair-row{display:grid;grid-template-columns:52px 1fr;gap:8px;margin-bottom:2px}
.pair-label{color:var(--sub);font-size:11px;padding-top:4px}
.pair-text{font-size:15px;line-height:1.85;color:var(--text);word-break:break-word}
.pair-score{font-size:12px;color:var(--muted);margin-top:4px}
.sep{height:1px;background:#F1F5F9;margin:12px 0}
</style></head><body><main>"#,
    );

    html.push_str("<header class=\"hero\"><h1>AsrMtBench MT 评测报告</h1></header>");

    html.push_str("<section class=\"cards\">");
    card(
        &mut html,
        "BLEU",
        &format_metric(report.summary.bleu),
        "0–100",
        if report.summary.bleu.is_some() {
            ""
        } else {
            "na"
        },
    );
    card(
        &mut html,
        "chrF++",
        &format_metric(report.summary.chrfpp),
        "0–100",
        if report.summary.chrfpp.is_some() {
            "ser"
        } else {
            "na"
        },
    );
    card(
        &mut html,
        "COMETKiwi",
        &format_metric(report.summary.cometkiwi),
        "0–1 实验性",
        if report.summary.cometkiwi.is_some() {
            "entity"
        } else {
            "na"
        },
    );
    html.push_str("</section>");

    html.push_str(
        r#"<div class="pair-block"><div class="pair-head"><div class="pair-title">整段对照</div><div class="pair-hint">上参考 · 下待评 · 一句接一句</div></div>"#,
    );
    for (index, sample) in report.samples.iter().enumerate() {
        if index > 0 {
            html.push_str("<div class=\"sep\"></div>");
        }
        html.push_str("<div class=\"pair\">");
        if let Some(source) = &sample.source {
            html.push_str(&format!(
                "<div class=\"pair-row\"><div class=\"pair-label\">源文</div><div class=\"pair-text\">{}</div></div>",
                escape(source)
            ));
        }
        if !sample.references.is_empty() {
            html.push_str(&format!(
                "<div class=\"pair-row\"><div class=\"pair-label\">参考</div><div class=\"pair-text\">{}</div></div>",
                escape(&sample.references.join(" || "))
            ));
        }
        html.push_str(&format!(
            "<div class=\"pair-row\"><div class=\"pair-label\">待评</div><div class=\"pair-text\">{}</div></div>",
            escape(&sample.hypothesis)
        ));
        html.push_str(&format!(
            "<div class=\"pair-score\">BLEU {} · chrF++ {} · COMETKiwi {}</div>",
            escape(&format_metric(sample.bleu)),
            escape(&format_metric(sample.chrfpp)),
            escape(&format_metric(sample.cometkiwi))
        ));
        html.push_str("</div>");
    }
    html.push_str("</div>");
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

fn format_metric(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.2}"))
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
