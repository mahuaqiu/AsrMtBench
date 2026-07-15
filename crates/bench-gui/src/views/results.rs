//! 右侧结果区：五卡 + 整段只标错对照。

use bench_core::{AlignmentOperation, AsrSampleResult};
use eframe::egui::{self, Color32, FontId, RichText, TextFormat};

use crate::{
    app::{TaskKind, WorkbenchApp},
    theme::{
        ACCENT_ENTITY, ACCENT_SER, BG_PANEL, BORDER, ERR_DEL_BG, ERR_DEL_FG, ERR_INS_BG,
        ERR_INS_FG, ERR_SUB_BG, ERR_SUB_FG, PRIMARY, TEXT, TEXT_MUTED,
    },
    widgets::metric_card,
};

pub fn show(ui: &mut egui::Ui, app: &mut WorkbenchApp) {
    ui.label(RichText::new("评测结果").color(PRIMARY).strong().size(13.0));
    ui.add_space(8.0);
    if app.running {
        ui.add(egui::ProgressBar::new(app.progress).show_percentage());
        ui.add_space(8.0);
    }

    match app.task {
        TaskKind::Asr => draw_asr(ui, app),
        TaskKind::Mt => draw_mt(ui, app),
    }
}

fn draw_asr(ui: &mut egui::Ui, app: &WorkbenchApp) {
    if let Some(summary) = &app.asr_summary {
        let error_label = app.language.error_rate_label();
        let units_label = app.language.units_label();
        let error_value = format_rate(summary.error_rate);
        let sdi = format!(
            "替换 {} · 漏识 {} · 多识 {}",
            summary.substitutions, summary.deletions, summary.insertions
        );
        let ser_value = format_rate(summary.sentence_error_rate);
        let ser_sub = format!("{} 句有错", summary.error_sentences);
        let (entity_value, entity_sub, entity_accent) = match &summary.entity {
            Some(entity) => (
                entity
                    .f1
                    .map(|value| format!("{value:.3}"))
                    .unwrap_or_else(|| "—".to_owned()),
                format!(
                    "精确率 {} · 召回率 {}",
                    entity
                        .precision
                        .map(|value| format!("{value:.2}"))
                        .unwrap_or_else(|| "—".to_owned()),
                    entity
                        .recall
                        .map(|value| format!("{value:.2}"))
                        .unwrap_or_else(|| "—".to_owned())
                ),
                ACCENT_ENTITY,
            ),
            None => ("—".to_owned(), "未提供实体词典".to_owned(), TEXT_MUTED),
        };

        ui.columns(5, |columns| {
            metric_card(&mut columns[0], error_label, &error_value, &sdi, PRIMARY);
            metric_card(
                &mut columns[1],
                "句错率 SER",
                &ser_value,
                &ser_sub,
                ACCENT_SER,
            );
            metric_card(
                &mut columns[2],
                "Entity F1",
                &entity_value,
                &entity_sub,
                entity_accent,
            );
            metric_card(
                &mut columns[3],
                units_label,
                &summary.total_reference_units.to_string(),
                "标准侧参考单位",
                TEXT,
            );
            metric_card(
                &mut columns[4],
                "总句数",
                &summary.total_samples.to_string(),
                "行对齐样本",
                TEXT,
            );
        });
        ui.add_space(12.0);
    }

    egui::Frame::none()
        .fill(BG_PANEL)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .rounding(egui::Rounding::same(12.0))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("整段对照").strong().color(TEXT).size(14.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("上原文 · 下识别 · 仅标错误 · 一句接一句")
                            .small()
                            .color(TEXT_MUTED),
                    );
                });
            });
            ui.add_space(6.0);
            draw_error_legend(ui);
            ui.add_space(10.0);
            if app.asr_results.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new("运行后在此显示对照")
                            .color(TEXT_MUTED)
                            .size(16.0),
                    );
                });
                return;
            }
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (index, sample) in app.asr_results.iter().enumerate() {
                        if index > 0 {
                            ui.add_space(8.0);
                            let width = ui.available_width();
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 0.0, BORDER);
                            ui.add_space(10.0);
                        }
                        draw_pair(ui, sample);
                    }
                });
        });
}

fn draw_error_legend(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        legend_chip(ui, "替换", ERR_SUB_BG, ERR_SUB_FG);
        ui.label(RichText::new("红底红字").small().color(TEXT_MUTED));
        ui.add_space(10.0);
        legend_chip(ui, "漏识", ERR_DEL_BG, ERR_DEL_FG);
        ui.label(
            RichText::new("橙底删除线（仅原文）")
                .small()
                .color(TEXT_MUTED),
        );
        ui.add_space(10.0);
        legend_chip(ui, "多识", ERR_INS_BG, ERR_INS_FG);
        ui.label(
            RichText::new("蓝底下划线（仅识别）")
                .small()
                .color(TEXT_MUTED),
        );
        ui.add_space(10.0);
        ui.label(RichText::new("正确不着色").small().color(TEXT_MUTED));
    });
}

fn legend_chip(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::none()
        .fill(bg)
        .rounding(egui::Rounding::same(4.0))
        .inner_margin(egui::Margin::symmetric(8.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).strong().size(11.0));
        });
}

fn draw_pair(ui: &mut egui::Ui, sample: &AsrSampleResult) {
    let (ref_job, hyp_job) = build_alignment_jobs(sample);
    // 原文/识别两列固定宽标签，贴近设计稿的 52px 标签列
    egui::Grid::new(format!("pair-{}", sample.id))
        .num_columns(2)
        .spacing([8.0, 2.0])
        .min_col_width(52.0)
        .show(ui, |ui| {
            ui.label(RichText::new("原文").color(TEXT_MUTED).size(11.0));
            ui.label(ref_job);
            ui.end_row();
            ui.label(RichText::new("识别").color(TEXT_MUTED).size(11.0));
            ui.label(hyp_job);
            ui.end_row();
        });
}

fn build_alignment_jobs(
    sample: &AsrSampleResult,
) -> (egui::text::LayoutJob, egui::text::LayoutJob) {
    let mut ref_job = egui::text::LayoutJob::default();
    let mut hyp_job = egui::text::LayoutJob::default();
    let font = FontId::proportional(15.0);

    for cell in &sample.alignment {
        match &cell.operation {
            AlignmentOperation::Correct {
                reference,
                hypothesis,
            } => {
                append(
                    &mut ref_job,
                    reference,
                    TEXT,
                    Color32::TRANSPARENT,
                    false,
                    false,
                    &font,
                );
                append(
                    &mut hyp_job,
                    hypothesis,
                    TEXT,
                    Color32::TRANSPARENT,
                    false,
                    false,
                    &font,
                );
            }
            AlignmentOperation::Substitute {
                reference,
                hypothesis,
            } => {
                append(
                    &mut ref_job,
                    reference,
                    ERR_SUB_FG,
                    ERR_SUB_BG,
                    false,
                    false,
                    &font,
                );
                append(
                    &mut hyp_job,
                    hypothesis,
                    ERR_SUB_FG,
                    ERR_SUB_BG,
                    false,
                    true,
                    &font,
                );
            }
            AlignmentOperation::Delete { reference } => {
                append(
                    &mut ref_job,
                    reference,
                    ERR_DEL_FG,
                    ERR_DEL_BG,
                    true,
                    false,
                    &font,
                );
            }
            AlignmentOperation::Insert { hypothesis } => {
                append(
                    &mut hyp_job,
                    hypothesis,
                    ERR_INS_FG,
                    ERR_INS_BG,
                    false,
                    true,
                    &font,
                );
            }
        }
    }
    (ref_job, hyp_job)
}

fn append(
    job: &mut egui::text::LayoutJob,
    text: &str,
    color: Color32,
    background: Color32,
    strikethrough: bool,
    underline: bool,
    font: &FontId,
) {
    let mut format = TextFormat {
        font_id: font.clone(),
        color,
        background,
        ..Default::default()
    };
    if strikethrough {
        format.strikethrough = egui::Stroke::new(1.0, color);
    }
    if underline {
        format.underline = egui::Stroke::new(1.0, color);
    }
    job.append(text, 0.0, format);
}

fn draw_mt(ui: &mut egui::Ui, app: &WorkbenchApp) {
    if let Some(summary) = &app.mt_summary {
        ui.columns(4, |columns| {
            metric_card(
                &mut columns[0],
                "BLEU",
                &format_metric(summary.bleu),
                "0–100",
                PRIMARY,
            );
            metric_card(
                &mut columns[1],
                "chrF",
                &format_metric(summary.chrf),
                "0–100",
                ACCENT_SER,
            );
            metric_card(
                &mut columns[2],
                "chrF++",
                &format_metric(summary.chrfpp),
                "0–100",
                ACCENT_ENTITY,
            );
            metric_card(
                &mut columns[3],
                "COMETKiwi",
                &format_metric(summary.cometkiwi),
                "0–1 实验性",
                TEXT,
            );
        });
        ui.add_space(12.0);
    }

    egui::Frame::none()
        .fill(BG_PANEL)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .rounding(egui::Rounding::same(12.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.label(RichText::new("句级结果").strong().color(TEXT));
            ui.add_space(8.0);
            if app.mt_results.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new("运行后在此显示译文对照")
                            .color(TEXT_MUTED)
                            .size(16.0),
                    );
                });
                return;
            }
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (index, sample) in app.mt_results.iter().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        if let Some(source) = &sample.source {
                            ui.label(RichText::new(format!("源文：{source}")).color(TEXT));
                        }
                        if !sample.references.is_empty() {
                            ui.label(
                                RichText::new(format!("参考：{}", sample.references.join(" || ")))
                                    .color(TEXT),
                            );
                        }
                        ui.label(RichText::new(format!("待评：{}", sample.hypothesis)).color(TEXT));
                        ui.label(
                            RichText::new(format!(
                                "BLEU {} · chrF {} · COMETKiwi {}",
                                format_metric(sample.bleu),
                                format_metric(sample.chrf),
                                format_metric(sample.cometkiwi)
                            ))
                            .small()
                            .color(TEXT_MUTED),
                        );
                    }
                });
        });
}

fn format_rate(value: Option<f64>) -> String {
    value
        .map(|value| format!("{:.2}%", value * 100.0))
        .unwrap_or_else(|| "N/A".to_owned())
}

fn format_metric(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.4}"))
        .unwrap_or_else(|| "N/A".to_owned())
}
