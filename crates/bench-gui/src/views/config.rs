//! 左侧配置区。

use std::path::Path;

use bench_core::{AsrLanguage, BleuTokenizer};
use eframe::egui::{self, RichText};

use crate::{
    app::{TaskKind, WorkbenchApp},
    theme::{
        self, BG_SOFT, BORDER, PRIMARY, PRIMARY_BORDER, PRIMARY_SOFT, TEXT, TEXT_MUTED, TEXT_SUB,
    },
    widgets::{file_row, folder_row},
};

pub fn show(ui: &mut egui::Ui, app: &mut WorkbenchApp) {
    theme::section_title(ui, "任务配置");
    ui.add_space(12.0);
    match app.task {
        TaskKind::Asr => draw_asr(ui, app),
        TaskKind::Mt => draw_mt(ui, app),
    }
    ui.add_space(12.0);
    thin_sep(ui);
    ui.add_space(12.0);
    folder_row(ui, "输出文件夹", &mut app.output_dir);
}

fn draw_asr(ui: &mut egui::Ui, app: &mut WorkbenchApp) {
    ui.label(
        RichText::new("评测语言")
            .color(TEXT_MUTED)
            .strong()
            .size(12.0),
    );
    ui.add_space(6.0);
    language_chip(
        ui,
        &mut app.language,
        AsrLanguage::Chinese,
        "中文 · 字错率 CER",
    );
    ui.add_space(6.0);
    language_chip(
        ui,
        &mut app.language,
        AsrLanguage::English,
        "英文 · 词错率 WER",
    );
    ui.add_space(14.0);
    file_row(ui, "标准文本 TXT", &mut app.asr_reference_path);
    ui.add_space(10.0);
    file_row(ui, "识别文本 TXT", &mut app.asr_hypothesis_path);
    ui.add_space(10.0);
    file_row(ui, "实体词典（可选）", &mut app.asr_entities_path);

    // 设计稿式路径摘要（basename）
    let summary = [
        ("标准", basename(&app.asr_reference_path)),
        ("识别", basename(&app.asr_hypothesis_path)),
        ("实体", basename(&app.asr_entities_path)),
        ("输出", output_label(&app.output_dir)),
    ];
    if summary.iter().any(|(_, v)| !v.is_empty() && *v != "—") {
        ui.add_space(12.0);
        egui::Frame::none()
            .fill(BG_SOFT)
            .stroke(egui::Stroke::new(1.0, BORDER))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::symmetric(12.0, 10.0))
            .show(ui, |ui| {
                for (i, (k, v)) in summary.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(2.0);
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{k}")).color(TEXT_MUTED).size(12.0));
                        ui.label(RichText::new(v).color(TEXT).size(12.0));
                    });
                }
            });
    }
}

fn draw_mt(ui: &mut egui::Ui, app: &mut WorkbenchApp) {
    ui.label(RichText::new("指标").color(TEXT_MUTED).strong().size(12.0));
    ui.checkbox(&mut app.metrics_bleu, "BLEU");
    ui.checkbox(&mut app.metrics_chrf, "chrF");
    ui.checkbox(&mut app.metrics_chrfpp, "chrF++");
    ui.checkbox(&mut app.metrics_cometkiwi, "COMETKiwi（实验性）");

    let need_ref = app.metrics_bleu || app.metrics_chrf || app.metrics_chrfpp;
    let need_src = app.metrics_cometkiwi;

    ui.add_space(10.0);
    if need_src {
        file_row(ui, "源文 TXT", &mut app.mt_source_path);
        ui.add_space(8.0);
    }
    if need_ref {
        file_row(ui, "参考译文 TXT", &mut app.mt_reference_path);
        ui.add_space(8.0);
    }
    file_row(ui, "待评译文 TXT", &mut app.mt_hypothesis_path);

    if need_ref {
        ui.add_space(10.0);
        ui.label(
            RichText::new("BLEU tokenizer")
                .color(TEXT_MUTED)
                .strong()
                .size(12.0),
        );
        egui::ComboBox::from_id_salt("bleu-tokenizer")
            .selected_text(match app.bleu_tokenizer {
                BleuTokenizer::None => "none",
                BleuTokenizer::ThirteenA => "13a",
                BleuTokenizer::Zh => "zh",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.bleu_tokenizer, BleuTokenizer::None, "none");
                ui.selectable_value(&mut app.bleu_tokenizer, BleuTokenizer::ThirteenA, "13a");
                ui.selectable_value(&mut app.bleu_tokenizer, BleuTokenizer::Zh, "zh");
            });
    }

    if app.metrics_cometkiwi {
        ui.add_space(10.0);
        ui.label(
            RichText::new("COMETKiwi")
                .color(TEXT_MUTED)
                .strong()
                .size(12.0),
        );
        file_row(ui, "模型目录", &mut app.cometkiwi_model_dir);
        file_row(ui, "Marian 运行时", &mut app.cometkiwi_runtime);
        ui.checkbox(
            &mut app.cometkiwi_license_acknowledged,
            "已阅读 CC BY-NC-SA 4.0 许可",
        );
        ui.label(
            RichText::new("实验性能力；权威分数比对未完成")
                .small()
                .color(TEXT_SUB),
        );
    }
}

fn language_chip(ui: &mut egui::Ui, current: &mut AsrLanguage, value: AsrLanguage, label: &str) {
    // 设计稿：文字居中、圆角 8px、选中浅靛蓝底 + 紫边
    let selected = *current == value;
    let (fill, text_color, stroke) = if selected {
        (
            PRIMARY_SOFT,
            PRIMARY,
            egui::Stroke::new(1.5, PRIMARY_BORDER),
        )
    } else {
        (BG_SOFT, TEXT_MUTED, egui::Stroke::new(1.0, BORDER))
    };

    let desired = egui::vec2(ui.available_width(), 36.0);
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect(rect, egui::Rounding::same(8.0), fill, stroke);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(12.0),
        text_color,
    );
    if response.clicked() {
        *current = value;
    }
    // 悬停时略加深边框，反馈可选
    if response.hovered() && !selected {
        ui.painter().rect_stroke(
            rect,
            egui::Rounding::same(8.0),
            egui::Stroke::new(1.0, PRIMARY_BORDER),
        );
    }
}

fn thin_sep(ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER);
}

fn basename(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return "—".to_owned();
    }
    Path::new(trimmed)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(trimmed)
        .to_owned()
}

fn output_label(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        "reports/".to_owned()
    } else {
        basename(trimmed)
    }
}
