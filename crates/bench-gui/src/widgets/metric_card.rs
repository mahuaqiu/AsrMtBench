use eframe::egui::{self, Color32, Rounding, Sense, Stroke, Vec2};

use crate::theme::{BG_PANEL, BORDER, TEXT_MUTED};

pub fn metric_card(ui: &mut egui::Ui, label: &str, value: &str, subtitle: &str, accent: Color32) {
    // 略增高，容纳中文副标题（替换/漏识/多识）
    let size = Vec2::new(ui.available_width().max(110.0), 94.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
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
        egui::FontId::proportional(24.0),
        accent,
    );
    y += 30.0;
    // 副标题区域限宽，避免溢出卡片
    let galley = painter.layout(
        subtitle.to_owned(),
        egui::FontId::proportional(11.0),
        TEXT_MUTED,
        (rect.width() - pad_x * 2.0).max(40.0),
    );
    painter.galley(egui::pos2(rect.left() + pad_x, y), galley, TEXT_MUTED);
}
