//! 路径输入行：文件 / 文件夹选择（Task 8 接线）。

#![allow(dead_code)]

use eframe::egui::{self, RichText};

use crate::theme::{PRIMARY, PRIMARY_SOFT, TEXT_MUTED};

pub fn file_row(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(RichText::new(label).color(TEXT_MUTED).strong());
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(ui.available_width() - 72.0)
                .hint_text("选择 UTF-8 TXT"),
        );
        if ui
            .add(egui::Button::new(RichText::new("浏览").color(PRIMARY)).fill(PRIMARY_SOFT))
            .clicked()
        {
            if let Some(path) = rfd::FileDialog::new().pick_file() {
                *value = path.display().to_string();
            }
        }
    });
}

pub fn folder_row(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(RichText::new(label).color(TEXT_MUTED).strong());
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(ui.available_width() - 88.0)
                .hint_text("默认 reports/"),
        );
        if ui
            .add(egui::Button::new(RichText::new("文件夹").color(PRIMARY)).fill(PRIMARY_SOFT))
            .clicked()
        {
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                *value = path.display().to_string();
            }
        }
    });
    ui.label(
        RichText::new("只选目录 · 自动生成 HTML 文件名")
            .small()
            .color(TEXT_MUTED),
    );
}
