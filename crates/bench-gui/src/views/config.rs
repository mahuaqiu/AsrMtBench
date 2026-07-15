//! 左侧配置区。

use bench_core::{AsrLanguage, BleuTokenizer};
use eframe::egui::{self, RichText};

use crate::{
    app::{TaskKind, WorkbenchApp},
    theme::{PRIMARY, PRIMARY_SOFT, TEXT_MUTED},
    widgets::{file_row, folder_row},
};

pub fn show(ui: &mut egui::Ui, app: &mut WorkbenchApp) {
    ui.label(RichText::new("任务配置").color(PRIMARY).strong().size(13.0));
    ui.add_space(8.0);
    match app.task {
        TaskKind::Asr => draw_asr(ui, app),
        TaskKind::Mt => draw_mt(ui, app),
    }
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);
    folder_row(ui, "输出文件夹", &mut app.output_dir);
}

fn draw_asr(ui: &mut egui::Ui, app: &mut WorkbenchApp) {
    ui.label(RichText::new("评测语言").color(TEXT_MUTED).strong());
    ui.add_space(4.0);
    // 纵向芯片，贴近设计稿左侧语言切换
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
    ui.add_space(6.0);
    ui.label(
        RichText::new("不再选择字符/单词/字素；由语言自动决定切分单位")
            .small()
            .color(TEXT_MUTED),
    );
    ui.add_space(12.0);
    file_row(ui, "标准文本 TXT", &mut app.asr_reference_path);
    ui.add_space(8.0);
    file_row(ui, "识别文本 TXT", &mut app.asr_hypothesis_path);
    ui.add_space(8.0);
    file_row(ui, "实体词典（可选）", &mut app.asr_entities_path);
}

fn draw_mt(ui: &mut egui::Ui, app: &mut WorkbenchApp) {
    ui.label(RichText::new("指标").color(TEXT_MUTED).strong());
    ui.checkbox(&mut app.metrics_bleu, "BLEU");
    ui.checkbox(&mut app.metrics_chrf, "chrF");
    ui.checkbox(&mut app.metrics_chrfpp, "chrF++");
    ui.checkbox(&mut app.metrics_cometkiwi, "COMETKiwi（实验性）");

    let need_ref = app.metrics_bleu || app.metrics_chrf || app.metrics_chrfpp;
    let need_src = app.metrics_cometkiwi;

    ui.add_space(8.0);
    if need_src {
        file_row(ui, "源文 TXT", &mut app.mt_source_path);
        ui.add_space(4.0);
    }
    if need_ref {
        file_row(ui, "参考译文 TXT", &mut app.mt_reference_path);
        ui.add_space(4.0);
    }
    file_row(ui, "待评译文 TXT", &mut app.mt_hypothesis_path);

    if need_ref {
        ui.add_space(8.0);
        ui.label(RichText::new("BLEU tokenizer").color(TEXT_MUTED).strong());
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
        ui.add_space(8.0);
        ui.label(RichText::new("COMETKiwi").color(TEXT_MUTED).strong());
        file_row(ui, "模型目录", &mut app.cometkiwi_model_dir);
        file_row(ui, "Marian 运行时", &mut app.cometkiwi_runtime);
        ui.checkbox(
            &mut app.cometkiwi_license_acknowledged,
            "已阅读 CC BY-NC-SA 4.0 许可",
        );
        ui.label(
            RichText::new("实验性能力；权威分数比对未完成")
                .small()
                .color(TEXT_MUTED),
        );
    }
}

fn language_chip(ui: &mut egui::Ui, current: &mut AsrLanguage, value: AsrLanguage, label: &str) {
    let selected = *current == value;
    let (fill, text, stroke) = if selected {
        (
            PRIMARY_SOFT,
            PRIMARY,
            egui::Stroke::new(1.5, egui::Color32::from_rgb(0xA5, 0xB4, 0xFC)),
        )
    } else {
        (
            egui::Color32::from_rgb(0xF8, 0xFA, 0xFC),
            TEXT_MUTED,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(0xE2, 0xE8, 0xF0)),
        )
    };
    let button = egui::Button::new(RichText::new(label).color(text).strong())
        .fill(fill)
        .stroke(stroke)
        .min_size(egui::vec2(ui.available_width(), 34.0));
    if ui.add(button).clicked() {
        *current = value;
    }
}
