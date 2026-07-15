//! 右侧结果区（Task 9 完整实现）。

use eframe::egui;

use crate::app::WorkbenchApp;

/// 绘制右侧结果占位。
pub fn show(ui: &mut egui::Ui, app: &mut WorkbenchApp) {
    ui.heading("结果");
    ui.add_space(8.0);
    if app.running {
        ui.add(egui::ProgressBar::new(app.progress).show_percentage());
    }
    ui.label(&app.status);
    ui.add_space(16.0);
    ui.centered_and_justified(|ui| {
        ui.label(
            egui::RichText::new("运行后在此显示对照")
                .weak()
                .size(16.0),
        );
    });
}
