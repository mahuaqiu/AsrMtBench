#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod theme;
mod views;
mod widgets;
mod workers;

use eframe::egui;
use std::sync::Arc;

fn load_app_icon() -> Option<Arc<egui::IconData>> {
    // 靛蓝底 + 白色 ASR，替换默认 eframe 的 “e” 图标
    const PNG: &[u8] = include_bytes!("../assets/app-icon.png");
    match eframe::icon_data::from_png_bytes(PNG) {
        Ok(icon) => Some(Arc::new(icon)),
        Err(err) => {
            eprintln!("加载应用图标失败：{err}");
            None
        }
    }
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([960.0, 640.0])
        .with_title("AsrMtBench");
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "AsrMtBench",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(app::WorkbenchApp::default()))
        }),
    )
}
