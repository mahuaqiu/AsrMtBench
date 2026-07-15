use eframe::egui::{self, Color32, Rounding, Sense, Stroke, Vec2};

use crate::theme::{BG_PANEL, BORDER, TEXT_MUTED, TEXT_SUB};

pub fn metric_card(ui: &mut egui::Ui, label: &str, value: &str, subtitle: &str, accent: Color32) {
    // 设计稿卡片约 12px 圆角、白底浅边，副文案可选
    let height = if subtitle.is_empty() { 82.0 } else { 96.0 };
    let size = Vec2::new(ui.available_width().max(96.0), height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);

    // 轻阴影
    let shadow = rect.translate(egui::vec2(0.0, 1.0));
    painter.rect_filled(
        shadow,
        Rounding::same(12.0),
        Color32::from_rgba_unmultiplied(15, 23, 42, 12),
    );
    painter.rect(
        rect,
        Rounding::same(12.0),
        BG_PANEL,
        Stroke::new(1.0, BORDER),
    );

    let pad_x = 14.0;
    let mut y = rect.top() + 12.0;
    painter.text(
        egui::pos2(rect.left() + pad_x, y),
        egui::Align2::LEFT_TOP,
        label,
        egui::FontId::proportional(11.0),
        TEXT_MUTED,
    );
    y += 20.0;
    painter.text(
        egui::pos2(rect.left() + pad_x, y),
        egui::Align2::LEFT_TOP,
        value,
        egui::FontId::proportional(26.0),
        accent,
    );
    if !subtitle.is_empty() {
        y += 32.0;
        let galley = painter.layout(
            subtitle.to_owned(),
            egui::FontId::proportional(11.0),
            TEXT_SUB,
            (rect.width() - pad_x * 2.0).max(40.0),
        );
        painter.galley(egui::pos2(rect.left() + pad_x, y), galley, TEXT_SUB);
    }
}
