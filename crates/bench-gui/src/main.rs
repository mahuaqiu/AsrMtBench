#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod theme;
mod views;
mod widgets;
mod workers;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 640.0]),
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
