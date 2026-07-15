//! 左侧配置区（Task 8 完整实现）。

use eframe::egui;

use crate::app::WorkbenchApp;

/// 绘制左侧任务配置占位。
pub fn show(ui: &mut egui::Ui, app: &mut WorkbenchApp) {
    ui.heading("任务配置");
    ui.add_space(8.0);
    ui.label(egui::RichText::new("配置区脚手架（Task 8 接入）").weak());
    ui.add_space(12.0);
    ui.label(format!("当前任务：{}", app.task.label()));
    match app.task {
        crate::app::TaskKind::Asr => {
            ui.label(format!("语言：{}", app.language_label()));
            ui.label(format!(
                "标准：{}",
                empty_placeholder(&app.asr_reference_path)
            ));
            ui.label(format!(
                "识别：{}",
                empty_placeholder(&app.asr_hypothesis_path)
            ));
            ui.label(format!(
                "实体：{}",
                empty_placeholder(&app.asr_entities_path)
            ));
        }
        crate::app::TaskKind::Mt => {
            ui.label(format!(
                "指标：BLEU={} chrF={} chrF++={} COMETKiwi={}",
                app.metrics_bleu, app.metrics_chrf, app.metrics_chrfpp, app.metrics_cometkiwi
            ));
        }
    }
    ui.separator();
    ui.label(format!(
        "输出文件夹：{}",
        empty_placeholder(&app.output_dir)
    ));
}

fn empty_placeholder(value: &str) -> &str {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        "（未选择）"
    } else {
        trimmed
    }
}
