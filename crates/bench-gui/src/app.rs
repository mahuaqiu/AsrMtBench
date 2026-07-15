//! 工作台应用状态与布局壳。

use std::sync::{
    Arc,
    atomic::AtomicBool,
    mpsc::Receiver,
};

use bench_core::{
    AsrLanguage, AsrSampleResult, BleuTokenizer, EvaluationSummary, MtEvaluationSummary,
    MtSampleResult,
};
use eframe::egui;

use crate::{theme, views, workers::WorkerMessage};

/// 评测任务类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    Asr,
    Mt,
}

impl TaskKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Asr => "ASR",
            Self::Mt => "MT",
        }
    }
}

/// GUI 工作台主状态。
#[allow(dead_code)] // 配置/worker 字段由 Task 8–9 接线
pub struct WorkbenchApp {
    pub task: TaskKind,
    pub language: AsrLanguage,
    pub asr_reference_path: String,
    pub asr_hypothesis_path: String,
    pub asr_entities_path: String,
    pub mt_source_path: String,
    pub mt_reference_path: String,
    pub mt_hypothesis_path: String,
    pub output_dir: String,
    pub bleu_tokenizer: BleuTokenizer,
    pub metrics_bleu: bool,
    pub metrics_chrf: bool,
    pub metrics_chrfpp: bool,
    pub metrics_cometkiwi: bool,
    pub cometkiwi_model_dir: String,
    pub cometkiwi_runtime: String,
    pub cometkiwi_license_acknowledged: bool,
    pub status: String,
    pub progress: f32,
    pub running: bool,
    pub cancel: Option<Arc<AtomicBool>>,
    pub receiver: Option<Receiver<WorkerMessage>>,
    pub asr_results: Vec<AsrSampleResult>,
    pub asr_summary: Option<EvaluationSummary>,
    pub mt_results: Vec<MtSampleResult>,
    pub mt_summary: Option<MtEvaluationSummary>,
    pub selected: Option<usize>,
}

impl Default for WorkbenchApp {
    fn default() -> Self {
        Self {
            task: TaskKind::Asr,
            language: AsrLanguage::Chinese,
            asr_reference_path: String::new(),
            asr_hypothesis_path: String::new(),
            asr_entities_path: String::new(),
            mt_source_path: String::new(),
            mt_reference_path: String::new(),
            mt_hypothesis_path: String::new(),
            output_dir: String::new(),
            bleu_tokenizer: BleuTokenizer::None,
            metrics_bleu: true,
            metrics_chrf: true,
            metrics_chrfpp: false,
            metrics_cometkiwi: false,
            cometkiwi_model_dir: String::new(),
            cometkiwi_runtime: String::new(),
            cometkiwi_license_acknowledged: false,
            status: "请配置任务后运行评测".to_owned(),
            progress: 0.0,
            running: false,
            cancel: None,
            receiver: None,
            asr_results: Vec::new(),
            asr_summary: None,
            mt_results: Vec::new(),
            mt_summary: None,
            selected: None,
        }
    }
}

impl WorkbenchApp {
    pub fn language_label(&self) -> &'static str {
        match self.language {
            AsrLanguage::Chinese => "中文",
            AsrLanguage::English => "英文",
        }
    }

    fn draw_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(
                egui::RichText::new("AsrMtBench")
                    .color(theme::PRIMARY)
                    .strong(),
            );
            ui.separator();
            let previous = self.task;
            ui.selectable_value(&mut self.task, TaskKind::Asr, "ASR");
            ui.selectable_value(&mut self.task, TaskKind::Mt, "MT");
            if self.task != previous {
                self.clear_results();
            }
            ui.separator();
            let run = ui.add_enabled(!self.running, egui::Button::new("运行"));
            if run.clicked() {
                self.status = "运行逻辑将在 Task 8 接入".to_owned();
            }
            let stop = ui.add_enabled(self.running, egui::Button::new("停止"));
            if stop.clicked() {
                self.status = "取消逻辑将在 Task 8 接入".to_owned();
            }
        });
    }

    fn clear_results(&mut self) {
        self.asr_results.clear();
        self.asr_summary = None;
        self.mt_results.clear();
        self.mt_summary = None;
        self.selected = None;
        self.progress = 0.0;
        self.status = "已切换任务，结果已清空".to_owned();
    }
}

impl eframe::App for WorkbenchApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                    .stroke(egui::Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| self.draw_toolbar(ui));

        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::symmetric(16.0, 8.0))
                    .stroke(egui::Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&self.status)
                            .color(theme::TEXT_MUTED)
                            .size(13.0),
                    );
                    if self.running {
                        ui.spinner();
                    }
                });
            });

        egui::SidePanel::left("config")
            .resizable(true)
            .default_width(380.0)
            .min_width(260.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(16.0))
                    .stroke(egui::Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| views::config::show(ui, self));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_APP)
                    .inner_margin(egui::Margin::same(16.0)),
            )
            .show(ctx, |ui| views::results::show(ui, self));
    }
}
