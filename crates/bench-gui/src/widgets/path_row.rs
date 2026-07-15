use eframe::egui::{self, RichText};

use crate::theme::{BG_SOFT, BORDER, PRIMARY, PRIMARY_SOFT, TEXT, TEXT_MUTED, TEXT_SUB};

pub fn file_row(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(RichText::new(label).color(TEXT_MUTED).strong().size(12.0));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let edit = egui::TextEdit::singleline(value)
            .desired_width((ui.available_width() - 72.0).max(80.0))
            .hint_text("选择 UTF-8 文件")
            .frame(true);
        ui.add(edit);
        if ui
            .add(
                egui::Button::new(RichText::new("浏览").color(PRIMARY).strong().size(12.0))
                    .fill(PRIMARY_SOFT)
                    .stroke(egui::Stroke::new(1.0, BORDER))
                    .min_size(egui::vec2(56.0, 28.0)),
            )
            .clicked()
        {
            if let Some(path) = rfd::FileDialog::new().pick_file() {
                *value = path.display().to_string();
            }
        }
    });
}

pub fn folder_row(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(RichText::new(label).color(TEXT_MUTED).strong().size(12.0));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let edit = egui::TextEdit::singleline(value)
            .desired_width((ui.available_width() - 80.0).max(80.0))
            .hint_text("默认 reports/")
            .frame(true);
        ui.add(edit);
        if ui
            .add(
                egui::Button::new(RichText::new("文件夹").color(PRIMARY).strong().size(12.0))
                    .fill(PRIMARY_SOFT)
                    .stroke(egui::Stroke::new(1.0, BORDER))
                    .min_size(egui::vec2(64.0, 28.0)),
            )
            .clicked()
        {
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                *value = path.display().to_string();
            }
        }
    });
}

/// 设计稿风格：选中后在左侧以摘要卡展示路径 basename
#[allow(dead_code)]
pub fn path_summary_card(ui: &mut egui::Ui, lines: &[(&str, &str)]) {
    egui::Frame::none()
        .fill(BG_SOFT)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, |ui| {
            for (i, (k, v)) in lines.iter().enumerate() {
                if i > 0 {
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(*k).color(TEXT_MUTED).size(12.0));
                    ui.label(RichText::new(*v).color(TEXT).size(12.0));
                });
            }
            if lines.is_empty() {
                ui.label(RichText::new("尚未选择文件").color(TEXT_SUB).size(12.0));
            }
        });
}
