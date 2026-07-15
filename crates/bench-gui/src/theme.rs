//! 浅色靛蓝主题 token 与字体配置。

#![allow(dead_code)]

use std::path::PathBuf;

use eframe::egui::{self, Color32, Rounding, Stroke, Visuals};

pub const BG_APP: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
pub const BG_PANEL: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const BG_SOFT: Color32 = Color32::from_rgb(0xF8, 0xFA, 0xFC);
pub const BORDER: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);
pub const TEXT: Color32 = Color32::from_rgb(0x0F, 0x17, 0x2A);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x64, 0x74, 0x8B);
pub const TEXT_SUB: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);
pub const PRIMARY: Color32 = Color32::from_rgb(0x4F, 0x46, 0xE5);
pub const PRIMARY_SOFT: Color32 = Color32::from_rgb(0xEE, 0xF2, 0xFF);
pub const PRIMARY_BORDER: Color32 = Color32::from_rgb(0xA5, 0xB4, 0xFC);
pub const ACCENT_SER: Color32 = Color32::from_rgb(0x0E, 0xA5, 0xE9);
pub const ACCENT_ENTITY: Color32 = Color32::from_rgb(0x7C, 0x3A, 0xED);
pub const ERR_SUB_BG: Color32 = Color32::from_rgb(0xFE, 0xCA, 0xCA);
pub const ERR_SUB_FG: Color32 = Color32::from_rgb(0xB9, 0x1C, 0x1C);
pub const ERR_DEL_BG: Color32 = Color32::from_rgb(0xFE, 0xD7, 0xAA);
pub const ERR_DEL_FG: Color32 = Color32::from_rgb(0x9A, 0x34, 0x12);
pub const ERR_INS_BG: Color32 = Color32::from_rgb(0xBF, 0xDB, 0xFE);
pub const ERR_INS_FG: Color32 = Color32::from_rgb(0x1E, 0x40, 0xAF);

pub fn apply(ctx: &egui::Context) {
    configure_fonts(ctx);

    let mut visuals = Visuals::light();
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_APP;
    visuals.extreme_bg_color = BG_APP;
    visuals.faint_bg_color = PRIMARY_SOFT;
    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.bg_fill = BG_SOFT;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_MUTED);
    visuals.widgets.hovered.bg_fill = PRIMARY_SOFT;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, PRIMARY);
    visuals.widgets.active.bg_fill = PRIMARY;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.selection.bg_fill = PRIMARY_SOFT;
    visuals.selection.stroke = Stroke::new(1.0, PRIMARY);
    visuals.override_text_color = Some(TEXT);
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0);
    visuals.widgets.inactive.rounding = Rounding::same(8.0);
    visuals.widgets.hovered.rounding = Rounding::same(8.0);
    visuals.widgets.active.rounding = Rounding::same(8.0);
    // 弱化默认分隔线，贴近设计稿浅色分割
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    ctx.set_style(style);
}

/// 设计稿小节区标题：小字 + 字距 + 靛蓝
pub fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .color(PRIMARY)
            .strong()
            .size(11.0)
            .extra_letter_spacing(1.2),
    );
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    #[cfg(target_os = "windows")]
    {
        let windows_dir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let candidates = [
            windows_dir.join(r"Fonts\msyh.ttc"),
            windows_dir.join(r"Fonts\simhei.ttf"),
            windows_dir.join(r"Fonts\simsun.ttc"),
            windows_dir.join(r"Fonts\Deng.ttf"),
        ];
        for path in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                let font_name = "asrmtbench-cjk".to_owned();
                fonts
                    .font_data
                    .insert(font_name.clone(), egui::FontData::from_owned(bytes));
                for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                    if let Some(fonts) = fonts.families.get_mut(&family) {
                        fonts.insert(0, font_name.clone());
                    }
                }
                break;
            }
        }
    }

    ctx.set_fonts(fonts);
}
