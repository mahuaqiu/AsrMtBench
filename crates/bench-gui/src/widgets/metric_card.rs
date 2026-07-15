//! 结果区指标卡片（Task 9 完善样式）。

#![allow(dead_code)]

use eframe::egui::{self, Color32, Rounding, Sense, Stroke, Vec2};

use crate::theme::{BG_PANEL, BORDER, TEXT_MUTED};

/// 指标卡：标签 + 大字数值 + 副文案。
pub fn metric_card(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    subtitle: &str,
    accent: Color32,
) {
    let size = Vec2::new(ui.available_width(), 86.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect(
        rect,
        Rounding::same(12.0),
        BG_PANEL,
        Stroke::new(1.0, BORDER),
    );
    let mut y = rect.top() + 12.0;
    painter.text(
        egui::pos2(rect.left() + 14.0, y),
        egui::Align2::LEFT_TOP,
        label,
        egui::FontId::proportional(12.0),
        TEXT_MUTED,
    );
    y += 22.0;
    painter.text(
        egui::pos2(rect.left() + 14.0, y),
        egui::Align2::LEFT_TOP,
        value,
        egui::FontId::proportional(24.0),
        accent,
    );
    y += 30.0;
    painter.text(
        egui::pos2(rect.left() + 14.0, y),
        egui::Align2::LEFT_TOP,
        subtitle,
        egui::FontId::proportional(11.0),
        TEXT_MUTED,
    );
}
