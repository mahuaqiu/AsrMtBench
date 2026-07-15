#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
};

use bench_asr::evaluate_samples as evaluate_asr_samples;
use bench_core::{
    AsrEvaluationConfig, AsrSampleResult, AsrUnit, BleuConfig, BleuSmoothing, BleuTokenizer,
    CometKiwiConfig, EvaluationSummary, MtEvaluationConfig, MtEvaluationSummary, MtSampleResult,
    REPORT_SCHEMA_VERSION, RunMetadata,
};
use bench_io::{read_asr_csv, read_asr_jsonl, read_asr_txt_pair, read_mt_csv, read_mt_jsonl};
use bench_mt::evaluate_samples as evaluate_mt_samples;
use bench_report::{write_csv, write_html, write_json, write_mt_csv, write_mt_html, write_mt_json};
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TaskKind {
    Asr,
    Mt,
}

#[derive(Debug)]
enum WorkerMessage {
    Progress(String),
    AsrDone {
        results: Vec<AsrSampleResult>,
        summary: EvaluationSummary,
    },
    MtDone {
        results: Vec<MtSampleResult>,
        summary: MtEvaluationSummary,
    },
    Failed(String),
    Cancelled,
}

enum AsrInput {
    Structured(PathBuf),
    TxtPair {
        reference: PathBuf,
        hypothesis: PathBuf,
    },
}

struct WorkbenchApp {
    task: TaskKind,
    input_path: String,
    asr_reference_path: String,
    asr_hypothesis_path: String,
    output_path: String,
    asr_unit: AsrUnit,
    bleu_tokenizer: BleuTokenizer,
    metrics_bleu: bool,
    metrics_chrf: bool,
    metrics_chrfpp: bool,
    metrics_cometkiwi: bool,
    cometkiwi_model_dir: String,
    cometkiwi_runtime: String,
    cometkiwi_license_acknowledged: bool,
    status: String,
    progress: f32,
    running: bool,
    cancel: Option<Arc<AtomicBool>>,
    receiver: Option<Receiver<WorkerMessage>>,
    asr_results: Vec<AsrSampleResult>,
    asr_summary: Option<EvaluationSummary>,
    mt_results: Vec<MtSampleResult>,
    mt_summary: Option<MtEvaluationSummary>,
    selected: Option<usize>,
}

impl Default for WorkbenchApp {
    fn default() -> Self {
        Self {
            task: TaskKind::Asr,
            input_path: String::new(),
            asr_reference_path: String::new(),
            asr_hypothesis_path: String::new(),
            output_path: String::new(),
            asr_unit: AsrUnit::Character,
            bleu_tokenizer: BleuTokenizer::None,
            metrics_bleu: true,
            metrics_chrf: true,
            metrics_chrfpp: false,
            metrics_cometkiwi: false,
            cometkiwi_model_dir: String::new(),
            cometkiwi_runtime: String::new(),
            cometkiwi_license_acknowledged: false,
            status: "请选择两个 UTF-8 TXT 文件，或使用结构化输入".to_owned(),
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
    fn start(&mut self, ctx: &egui::Context) {
        if self.running {
            return;
        }
        let input = match self.task {
            TaskKind::Asr => {
                let reference = self.asr_reference_path.trim();
                let hypothesis = self.asr_hypothesis_path.trim();
                if !reference.is_empty() || !hypothesis.is_empty() {
                    if reference.is_empty() || hypothesis.is_empty() {
                        self.status = "请同时选择标准文本和识别文本 TXT".to_owned();
                        return;
                    }
                    AsrInput::TxtPair {
                        reference: PathBuf::from(reference),
                        hypothesis: PathBuf::from(hypothesis),
                    }
                } else if self.input_path.trim().is_empty() {
                    self.status = "请选择 ASR 输入文件".to_owned();
                    return;
                } else {
                    AsrInput::Structured(PathBuf::from(self.input_path.trim()))
                }
            }
            TaskKind::Mt => {
                if self.input_path.trim().is_empty() {
                    self.status = "请选择输入文件".to_owned();
                    return;
                }
                AsrInput::Structured(PathBuf::from(self.input_path.trim()))
            }
        };
        let (sender, receiver) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_for_worker = Arc::clone(&cancelled);
        let task = self.task;
        let output = if self.output_path.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(self.output_path.trim()))
        };
        let unit = self.asr_unit.clone();
        let tokenizer = self.bleu_tokenizer.clone();
        let metrics = (self.metrics_bleu, self.metrics_chrf, self.metrics_chrfpp);
        let cometkiwi = (
            self.metrics_cometkiwi,
            self.cometkiwi_model_dir.clone(),
            self.cometkiwi_runtime.clone(),
            self.cometkiwi_license_acknowledged,
        );
        self.running = true;
        self.progress = 0.05;
        self.status = "正在读取输入...".to_owned();
        self.cancel = Some(cancelled);
        self.receiver = Some(receiver);
        let repaint = ctx.clone();
        thread::spawn(move || {
            let result = match task {
                TaskKind::Asr => run_asr(input, output, unit, cancel_for_worker, &sender),
                TaskKind::Mt => run_mt(
                    match input {
                        AsrInput::Structured(path) => path,
                        AsrInput::TxtPair { .. } => unreachable!("MT 不使用双 TXT 输入"),
                    },
                    output,
                    tokenizer,
                    metrics,
                    cometkiwi,
                    cancel_for_worker,
                    &sender,
                ),
            };
            if let Err(message) = result {
                let _ = sender.send(WorkerMessage::Failed(message));
            }
            repaint.request_repaint();
        });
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
                    WorkerMessage::AsrDone { results, summary } => {
                        self.asr_results = results;
                        self.asr_summary = Some(summary);
                        self.mt_results.clear();
                        self.mt_summary = None;
                        self.status = "ASR 任务完成".to_owned();
                        self.progress = 1.0;
                        finished = true;
                    }
                    WorkerMessage::MtDone { results, summary } => {
                        self.mt_results = results;
                        self.mt_summary = Some(summary);
                        self.asr_results.clear();
                        self.asr_summary = None;
                        self.status = "MT 任务完成".to_owned();
                        self.progress = 1.0;
                        finished = true;
                    }
                    WorkerMessage::Failed(message) => {
                        self.status = format!("任务失败：{message}");
                        self.progress = 0.0;
                        finished = true;
                    }
                    WorkerMessage::Cancelled => {
                        self.status = "任务已取消，已完成结果已保留".to_owned();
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
        ui.horizontal(|ui| {
            ui.heading("AsrMtBench 工作台");
            ui.separator();
            ui.selectable_value(&mut self.task, TaskKind::Asr, "ASR");
            ui.selectable_value(&mut self.task, TaskKind::Mt, "MT");
            ui.separator();
            if ui.button("运行").clicked() {
                self.start(ctx);
            }
            if ui
                .add_enabled(self.running, egui::Button::new("停止"))
                .clicked()
            {
                if let Some(cancel) = &self.cancel {
                    cancel.store(true, Ordering::Relaxed);
                }
                self.status = "正在请求取消...".to_owned();
            }
        });
    }

    fn draw_config(&mut self, ui: &mut egui::Ui) {
        ui.heading("任务配置");
        match self.task {
            TaskKind::Asr => {
                ui.label("ASR 输入");
                ui.small("推荐：两个 UTF-8 TXT 文件，每行对应一个样本。");
                file_picker_row(ui, "标准文本 TXT", &mut self.asr_reference_path, false);
                file_picker_row(ui, "识别文本 TXT", &mut self.asr_hypothesis_path, false);
                ui.collapsing("高级：结构化单文件输入", |ui| {
                    ui.small("兼容 CSV、JSONL/NDJSON，需包含 id、reference、hypothesis 列或字段。");
                    file_picker_row(ui, "CSV/JSONL", &mut self.input_path, false);
                });
                ui.separator();
                ui.label("评测单位");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.asr_unit, AsrUnit::Character, "字符 CER");
                    ui.selectable_value(&mut self.asr_unit, AsrUnit::Word, "单词 WER");
                    ui.selectable_value(&mut self.asr_unit, AsrUnit::Grapheme, "字素 CER");
                });
                ui.small("字素是用户感知的最小字符单元，例如带组合音标的字母或一个完整 emoji；中文通常与字符相同。");
            }
            TaskKind::Mt => {
                file_picker_row(ui, "输入文件", &mut self.input_path, false);
                ui.label("指标");
                ui.checkbox(&mut self.metrics_bleu, "BLEU");
                ui.checkbox(&mut self.metrics_chrf, "chrF");
                ui.checkbox(&mut self.metrics_chrfpp, "chrF++");
                ui.checkbox(&mut self.metrics_cometkiwi, "COMETKiwi（实验性）");
                if self.metrics_cometkiwi {
                    ui.label("模型目录");
                    ui.text_edit_singleline(&mut self.cometkiwi_model_dir);
                    ui.label("Marian 运行时路径");
                    ui.text_edit_singleline(&mut self.cometkiwi_runtime);
                    ui.checkbox(
                        &mut self.cometkiwi_license_acknowledged,
                        "已阅读 CC BY-NC-SA 4.0 许可",
                    );
                    ui.small("官方固定样例尚未完成权威分数比对，当前功能仅供实验验证。");
                }
                ui.label("BLEU tokenizer");
                egui::ComboBox::from_id_salt("bleu-tokenizer")
                    .selected_text(match self.bleu_tokenizer {
                        BleuTokenizer::None => "none",
                        BleuTokenizer::ThirteenA => "13a",
                        BleuTokenizer::Zh => "zh",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.bleu_tokenizer, BleuTokenizer::None, "none");
                        ui.selectable_value(
                            &mut self.bleu_tokenizer,
                            BleuTokenizer::ThirteenA,
                            "13a",
                        );
                        ui.selectable_value(&mut self.bleu_tokenizer, BleuTokenizer::Zh, "zh");
                    });
                ui.small("MT 输入支持 reference、reference_2... 列或 references JSON 数组。");
            }
        }
        ui.separator();
        file_picker_row(ui, "输出报告（可选）", &mut self.output_path, true);
    }
    fn draw_results(&mut self, ui: &mut egui::Ui) {
        ui.heading("结果");
        if self.running {
            ui.add(egui::ProgressBar::new(self.progress).show_percentage());
        }
        ui.label(&self.status);
        match self.task {
            TaskKind::Asr => self.draw_asr_results(ui),
            TaskKind::Mt => self.draw_mt_results(ui),
        }
    }

    fn draw_asr_results(&mut self, ui: &mut egui::Ui) {
        if let Some(summary) = &self.asr_summary {
            ui.label(format!(
                "样本 {}，错误率 {}，C={} S={} D={} I={}",
                summary.total_samples,
                format_rate(summary.error_rate),
                summary.correct,
                summary.substitutions,
                summary.deletions,
                summary.insertions
            ));
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (index, result) in self.asr_results.iter().enumerate() {
                let selected = self.selected == Some(index);
                if ui
                    .selectable_label(
                        selected,
                        format!(
                            "{}  {}  S{} D{} I{}",
                            result.id,
                            format_rate(result.error_rate),
                            result.substitutions,
                            result.deletions,
                            result.insertions
                        ),
                    )
                    .clicked()
                {
                    self.selected = Some(index);
                }
            }
        });
        if let Some(index) = self.selected.and_then(|index| self.asr_results.get(index)) {
            ui.separator();
            ui.label(format!("标准：{}", index.reference));
            ui.label(format!("识别：{}", index.hypothesis));
            ui.label(format!("对齐：{}", alignment_text(index)));
        }
    }

    fn draw_mt_results(&mut self, ui: &mut egui::Ui) {
        if let Some(summary) = &self.mt_summary {
            ui.label(format!(
                "样本 {}，BLEU={}，chrF={}，chrF++={}",
                summary.total_samples,
                format_metric(summary.bleu),
                format_metric(summary.chrf),
                format_metric(summary.chrfpp)
            ));
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (index, result) in self.mt_results.iter().enumerate() {
                let selected = self.selected == Some(index);
                if ui
                    .selectable_label(
                        selected,
                        format!(
                            "{}  BLEU {}  chrF {}",
                            result.id,
                            format_metric(result.bleu),
                            format_metric(result.chrf)
                        ),
                    )
                    .clicked()
                {
                    self.selected = Some(index);
                }
            }
        });
        if let Some(index) = self.selected.and_then(|index| self.mt_results.get(index)) {
            ui.separator();
            ui.label(format!("源文：{}", index.source.as_deref().unwrap_or("")));
            ui.label(format!("标准：{}", index.references.join(" || ")));
            ui.label(format!("待评：{}", index.hypothesis));
            ui.label(format!("COMETKiwi：{}", format_metric(index.cometkiwi)));
        }
    }
}

impl eframe::App for WorkbenchApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker(ctx);
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| self.draw_toolbar(ui, ctx));
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                if self.running {
                    ui.spinner();
                }
            });
        });
        egui::SidePanel::left("config")
            .resizable(true)
            .show(ctx, |ui| self.draw_config(ui));
        egui::CentralPanel::default().show(ctx, |ui| self.draw_results(ui));
    }
}

fn file_picker_row(ui: &mut egui::Ui, label: &str, value: &mut String, save: bool) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::TextEdit::singleline(value).desired_width(220.0));
        let button_label = if save { "选择" } else { "浏览" };
        if ui.button(button_label).clicked() {
            let selected = if save {
                rfd::FileDialog::new().save_file()
            } else {
                rfd::FileDialog::new().pick_file()
            };
            if let Some(path) = selected {
                *value = path.display().to_string();
            }
        }
    });
}

fn run_asr(
    input: AsrInput,
    output: Option<PathBuf>,
    unit: AsrUnit,
    cancelled: Arc<AtomicBool>,
    sender: &mpsc::Sender<WorkerMessage>,
) -> Result<(), String> {
    let _ = sender.send(WorkerMessage::Progress("正在读取 ASR 数据...".to_owned()));
    let samples = match input {
        AsrInput::Structured(path) => load_asr(&path)?,
        AsrInput::TxtPair {
            reference,
            hypothesis,
        } => read_asr_txt_pair(&reference, &hypothesis).map_err(|error| error.to_string())?,
    };
    if cancelled.load(Ordering::Relaxed) {
        let _ = sender.send(WorkerMessage::Cancelled);
        return Ok(());
    }
    let config = AsrEvaluationConfig {
        unit,
        ..AsrEvaluationConfig::default()
    };
    let _ = sender.send(WorkerMessage::Progress("正在计算 ASR 对齐...".to_owned()));
    let (results, summary) =
        evaluate_asr_samples(&samples, &config, None).map_err(|error| error.to_string())?;
    if let Some(output) = output {
        let report = bench_core::EvaluationReport {
            schema_version: REPORT_SCHEMA_VERSION.to_owned(),
            run: run_metadata(),
            config,
            summary: summary.clone(),
            samples: results.clone(),
            diagnostics: Vec::new(),
        };
        write_asr_report(&report, &output)?;
    }
    let _ = sender.send(WorkerMessage::AsrDone { results, summary });
    Ok(())
}

fn run_mt(
    input: PathBuf,
    output: Option<PathBuf>,
    tokenizer: BleuTokenizer,
    metrics: (bool, bool, bool),
    cometkiwi: (bool, String, String, bool),
    cancelled: Arc<AtomicBool>,
    sender: &mpsc::Sender<WorkerMessage>,
) -> Result<(), String> {
    let _ = sender.send(WorkerMessage::Progress("正在读取 MT 数据...".to_owned()));
    let samples = load_mt(&input)?;
    if cancelled.load(Ordering::Relaxed) {
        let _ = sender.send(WorkerMessage::Cancelled);
        return Ok(());
    }
    let config = MtEvaluationConfig {
        bleu: metrics.0.then(|| BleuConfig {
            tokenizer,
            smoothing: BleuSmoothing::Exp,
            ..BleuConfig::default()
        }),
        chrf: metrics.1.then(bench_core::ChrfConfig::default),
        chrfpp: metrics.2.then(|| bench_core::ChrfConfig {
            word_order: 2,
            ..bench_core::ChrfConfig::default()
        }),
        cometkiwi: cometkiwi.0.then(|| CometKiwiConfig {
            model_dir: cometkiwi.1,
            runtime_executable: cometkiwi.2,
            expected_runtime_version: None,
            startup_timeout_ms: 30_000,
            batch_timeout_ms: 120_000,
            license_acknowledged: cometkiwi.3,
        }),
    };
    if config.bleu.is_none()
        && config.chrf.is_none()
        && config.chrfpp.is_none()
        && config.cometkiwi.is_none()
    {
        return Err("至少选择一个 MT 指标".to_owned());
    }
    let _ = sender.send(WorkerMessage::Progress("正在计算 MT 指标...".to_owned()));
    let (results, summary) =
        evaluate_mt_samples(&samples, &config).map_err(|error| error.to_string())?;
    if let Some(output) = output {
        let report = bench_core::MtEvaluationReport {
            schema_version: REPORT_SCHEMA_VERSION.to_owned(),
            run: run_metadata(),
            config,
            summary: summary.clone(),
            samples: results.clone(),
            diagnostics: Vec::new(),
        };
        write_mt_report(&report, &output)?;
    }
    let _ = sender.send(WorkerMessage::MtDone { results, summary });
    Ok(())
}

fn load_asr(path: &Path) -> Result<Vec<bench_core::AsrSample>, String> {
    match extension(path).as_str() {
        "csv" => read_asr_csv(path).map_err(|error| error.to_string()),
        "jsonl" | "ndjson" => read_asr_jsonl(path).map_err(|error| error.to_string()),
        _ => Err("输入必须是 CSV、JSONL 或 TXT 双文件".to_owned()),
    }
}

fn load_mt(path: &Path) -> Result<Vec<bench_core::MtSample>, String> {
    match extension(path).as_str() {
        "csv" => read_mt_csv(path).map_err(|error| error.to_string()),
        "jsonl" | "ndjson" => read_mt_jsonl(path).map_err(|error| error.to_string()),
        _ => Err("输入必须是 CSV、JSONL 或 TXT 双文件".to_owned()),
    }
}

fn write_asr_report(report: &bench_core::EvaluationReport, path: &Path) -> Result<(), String> {
    match extension(path).as_str() {
        "json" => write_json(report, path),
        "csv" => write_csv(report, path),
        "html" | "htm" => write_html(report, path),
        _ => return Err("ASR 导出文件必须使用 json、csv 或 html 扩展名".to_owned()),
    }
    .map_err(|error| error.to_string())
}

fn write_mt_report(report: &bench_core::MtEvaluationReport, path: &Path) -> Result<(), String> {
    match extension(path).as_str() {
        "json" => write_mt_json(report, path),
        "csv" => write_mt_csv(report, path),
        "html" | "htm" => write_mt_html(report, path),
        _ => return Err("MT 导出文件必须使用 json、csv 或 html 扩展名".to_owned()),
    }
    .map_err(|error| error.to_string())
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn run_metadata() -> RunMetadata {
    RunMetadata {
        application: "AsrMtBench GUI".to_owned(),
        application_version: env!("CARGO_PKG_VERSION").to_owned(),
        generated_at_unix_seconds: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or_default(),
        platform: std::env::consts::OS.to_owned(),
    }
}

fn format_rate(value: Option<f64>) -> String {
    value
        .map(|value| format!("{:.2}%", value * 100.0))
        .unwrap_or_else(|| "N/A".to_owned())
}

fn format_metric(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.4}"))
        .unwrap_or_else(|| "N/A".to_owned())
}

fn alignment_text(result: &AsrSampleResult) -> String {
    result
        .alignment
        .iter()
        .map(|cell| match &cell.operation {
            bench_core::AlignmentOperation::Correct { reference, .. } => format!("C:{reference}"),
            bench_core::AlignmentOperation::Substitute {
                reference,
                hypothesis,
            } => format!("S:{reference}->{hypothesis}"),
            bench_core::AlignmentOperation::Delete { reference } => format!("D:{reference}"),
            bench_core::AlignmentOperation::Insert { hypothesis } => format!("I:{hypothesis}"),
        })
        .collect::<Vec<_>>()
        .join(" | ")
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
fn main() -> eframe::Result {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "AsrMtBench 工作台",
        options,
        Box::new(|creation_context| {
            configure_fonts(&creation_context.egui_ctx);
            Ok(Box::new(WorkbenchApp::default()))
        }),
    )
}
