//! 工作台应用状态与布局。

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
};

use bench_core::{
    AsrLanguage, AsrSampleResult, BleuTokenizer, EvaluationSummary, MtEvaluationSummary,
    MtSampleResult,
};

/// MT 评测语言映射到 BLEU tokenizer（产品面不暴露 tokenizer 名称）
fn mt_language_to_bleu_tokenizer(language: AsrLanguage) -> BleuTokenizer {
    match language {
        AsrLanguage::Chinese => BleuTokenizer::Zh,
        AsrLanguage::English => BleuTokenizer::ThirteenA,
    }
}
use eframe::egui::{self, RichText};

use crate::{
    theme::{self, PRIMARY},
    views,
    workers::{self, AsrJob, MtJob, WorkerMessage},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    Asr,
    Mt,
}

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
    /// MT 评测语言：中文→BLEU zh，英文→BLEU 13a（不向用户暴露 tokenizer 术语）
    pub mt_language: AsrLanguage,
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
            mt_language: AsrLanguage::Chinese,
            metrics_bleu: true,
            metrics_chrf: true,
            metrics_chrfpp: false,
            metrics_cometkiwi: false,
            cometkiwi_model_dir: String::new(),
            cometkiwi_runtime: String::new(),
            cometkiwi_license_acknowledged: false,
            status: "请选择 UTF-8 TXT 后运行评测".to_owned(),
            progress: 0.0,
            running: false,
            cancel: None,
            receiver: None,
            asr_results: Vec::new(),
            asr_summary: None,
            mt_results: Vec::new(),
            mt_summary: None,
        }
    }
}

impl WorkbenchApp {
    fn start(&mut self, ctx: &egui::Context) {
        if self.running {
            return;
        }
        match self.task {
            TaskKind::Asr => {
                let reference = self.asr_reference_path.trim();
                let hypothesis = self.asr_hypothesis_path.trim();
                if reference.is_empty() || hypothesis.is_empty() {
                    self.status = "请同时选择标准文本和识别文本 TXT".to_owned();
                    return;
                }
                let entities = {
                    let path = self.asr_entities_path.trim();
                    if path.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(path))
                    }
                };
                let job = AsrJob {
                    reference: PathBuf::from(reference),
                    hypothesis: PathBuf::from(hypothesis),
                    entities,
                    language: self.language,
                    output_dir: self.output_dir.clone(),
                };
                let (sender, receiver) = mpsc::channel();
                let cancel = Arc::new(AtomicBool::new(false));
                self.running = true;
                self.progress = 0.05;
                self.status = "正在启动 ASR 任务...".to_owned();
                self.cancel = Some(Arc::clone(&cancel));
                self.receiver = Some(receiver);
                workers::spawn_asr(job, cancel, sender, ctx.clone());
            }
            TaskKind::Mt => {
                let hypothesis = self.mt_hypothesis_path.trim();
                if hypothesis.is_empty() {
                    self.status = "请选择待评译文 TXT".to_owned();
                    return;
                }
                let optional = |value: &str| {
                    let trimmed = value.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(trimmed))
                    }
                };
                let job = MtJob {
                    source: optional(&self.mt_source_path),
                    reference: optional(&self.mt_reference_path),
                    hypothesis: PathBuf::from(hypothesis),
                    metrics_bleu: self.metrics_bleu,
                    metrics_chrf: self.metrics_chrf,
                    metrics_chrfpp: self.metrics_chrfpp,
                    metrics_cometkiwi: self.metrics_cometkiwi,
                    bleu_tokenizer: mt_language_to_bleu_tokenizer(self.mt_language),
                    cometkiwi_model_dir: self.cometkiwi_model_dir.clone(),
                    cometkiwi_runtime: self.cometkiwi_runtime.clone(),
                    cometkiwi_license_acknowledged: self.cometkiwi_license_acknowledged,
                    output_dir: self.output_dir.clone(),
                };
                let (sender, receiver) = mpsc::channel();
                let cancel = Arc::new(AtomicBool::new(false));
                self.running = true;
                self.progress = 0.05;
                self.status = "正在启动 MT 任务...".to_owned();
                self.cancel = Some(Arc::clone(&cancel));
                self.receiver = Some(receiver);
                workers::spawn_mt(job, cancel, sender, ctx.clone());
            }
        }
    }

    fn poll_worker(&mut self, ctx: &egui::Context) {
        let mut finished = false;
        if let Some(receiver) = &self.receiver {
            while let Ok(message) = receiver.try_recv() {
                match message {
                    WorkerMessage::Progress(message) => {
                        self.status = message;
                        self.progress = (self.progress + 0.2).min(0.9);
                    }
                    WorkerMessage::AsrDone {
                        results,
                        summary,
                        report_path,
                        report_error,
                    } => {
                        self.asr_results = results;
                        self.asr_summary = Some(summary);
                        self.mt_results.clear();
                        self.mt_summary = None;
                        self.progress = 1.0;
                        self.status = match (report_path, report_error) {
                            (Some(path), None) => format!("ASR 完成 · 报告已写入 {path}"),
                            (Some(path), Some(error)) => {
                                format!("ASR 完成 · 报告部分失败（{error}），路径 {path}")
                            }
                            (None, Some(error)) => {
                                format!("ASR 完成 · 报告写入失败：{error}")
                            }
                            (None, None) => "ASR 完成".to_owned(),
                        };
                        finished = true;
                    }
                    WorkerMessage::MtDone {
                        results,
                        summary,
                        report_path,
                        report_error,
                    } => {
                        self.mt_results = results;
                        self.mt_summary = Some(summary);
                        self.asr_results.clear();
                        self.asr_summary = None;
                        self.progress = 1.0;
                        self.status = match (report_path, report_error) {
                            (Some(path), None) => format!("MT 完成 · 报告已写入 {path}"),
                            (Some(path), Some(error)) => {
                                format!("MT 完成 · 报告部分失败（{error}），路径 {path}")
                            }
                            (None, Some(error)) => format!("MT 完成 · 报告写入失败：{error}"),
                            (None, None) => "MT 完成".to_owned(),
                        };
                        finished = true;
                    }
                    WorkerMessage::Failed(message) => {
                        self.status = format!("任务失败：{message}");
                        self.progress = 0.0;
                        finished = true;
                    }
                    WorkerMessage::Cancelled => {
                        self.status = "任务已取消".to_owned();
                        finished = true;
                    }
                }
            }
        }
        if finished {
            self.running = false;
            self.cancel = None;
            self.receiver = None;
        } else if self.running {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn draw_toolbar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // 整行固定高度，强制垂直居中，避免标题与 ASR/MT 胶囊错位
        const ROW_H: f32 = 36.0;
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), ROW_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_height(ROW_H);
                ui.add_space(4.0);
                ui.label(
                    RichText::new("AsrMtBench")
                        .color(PRIMARY)
                        .strong()
                        .size(16.0),
                );
                ui.add_space(14.0);

                // 设计稿：浅灰底胶囊分段，高度与标题行对齐
                let previous = self.task;
                egui::Frame::none()
                    .fill(theme::BG_APP)
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(3.0, 3.0))
                    .show(ui, |ui| {
                        ui.set_height(ROW_H - 6.0);
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            segment_button(ui, &mut self.task, TaskKind::Asr, "ASR");
                            segment_button(ui, &mut self.task, TaskKind::Mt, "MT");
                        });
                    });
                if self.task != previous {
                    self.clear_results();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // 未运行时不显示停止，界面更干净
                    if self.running {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("停止").color(theme::TEXT_MUTED))
                                    .fill(theme::BG_APP)
                                    .stroke(egui::Stroke::new(1.0, theme::BORDER))
                                    .min_size(egui::vec2(72.0, ROW_H)),
                            )
                            .clicked()
                        {
                            if let Some(cancel) = &self.cancel {
                                cancel.store(true, Ordering::Relaxed);
                            }
                            self.status = "正在请求取消...".to_owned();
                        }
                        ui.add_space(8.0);
                    }
                    let run = egui::Button::new(
                        RichText::new("▶  运行")
                            .color(egui::Color32::WHITE)
                            .strong()
                            .size(14.0),
                    )
                    .fill(PRIMARY)
                    .rounding(egui::Rounding::same(10.0))
                    .min_size(egui::vec2(104.0, ROW_H));
                    if ui.add_enabled(!self.running, run).clicked() {
                        self.start(ctx);
                    }
                });
            },
        );
    }

    fn clear_results(&mut self) {
        self.asr_results.clear();
        self.asr_summary = None;
        self.mt_results.clear();
        self.mt_summary = None;
        self.progress = 0.0;
        self.status = "已切换任务，结果已清空".to_owned();
    }
}

fn segment_button(ui: &mut egui::Ui, current: &mut TaskKind, value: TaskKind, label: &str) {
    let selected = *current == value;
    let (fill, text) = if selected {
        (PRIMARY, egui::Color32::WHITE)
    } else {
        (egui::Color32::TRANSPARENT, theme::TEXT_MUTED)
    };
    // 与标题行 36px 对齐：胶囊内按钮约 30px
    let button = egui::Button::new(RichText::new(label).color(text).strong().size(13.0))
        .fill(fill)
        .rounding(egui::Rounding::same(6.0))
        .min_size(egui::vec2(60.0, 30.0));
    if ui.add(button).clicked() {
        *current = value;
    }
}

impl eframe::App for WorkbenchApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker(ctx);

        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                    .stroke(egui::Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| self.draw_toolbar(ui, ctx));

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
                        RichText::new(&self.status)
                            .color(theme::TEXT_MUTED)
                            .size(13.0),
                    );
                    if self.running {
                        ui.spinner();
                    }
                });
            });

        // 设计稿左侧约 30%（1280 下约 360–384）
        egui::SidePanel::left("config")
            .resizable(true)
            .default_width(360.0)
            .min_width(280.0)
            .max_width(480.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::symmetric(16.0, 16.0))
                    .stroke(egui::Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| views::config::show(ui, self));
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_APP)
                    .inner_margin(egui::Margin::symmetric(18.0, 16.0)),
            )
            .show(ctx, |ui| views::results::show(ui, self));
    }
}
