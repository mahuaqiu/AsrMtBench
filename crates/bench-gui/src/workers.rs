//! 后台评测与报告写出。

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{SystemTime, UNIX_EPOCH},
};

use bench_asr::evaluate_samples as evaluate_asr_samples;
use bench_core::{
    AlignmentConfig, AsrEvaluationConfig, AsrLanguage, AsrSampleResult, BleuConfig, BleuSmoothing,
    BleuTokenizer, ChrfConfig, CometKiwiConfig, EvaluationSummary, MtEvaluationConfig,
    MtEvaluationSummary, MtSampleResult, REPORT_SCHEMA_VERSION, RunMetadata,
};
use bench_io::{read_asr_txt_pair, read_entity_lexicon, read_mt_txt_set};
use bench_mt::evaluate_samples as evaluate_mt_samples;
use bench_report::{write_html, write_mt_html};
use eframe::egui;

#[derive(Debug)]
pub enum WorkerMessage {
    Progress(String),
    AsrDone {
        results: Vec<AsrSampleResult>,
        summary: EvaluationSummary,
        report_path: Option<String>,
        report_error: Option<String>,
    },
    MtDone {
        results: Vec<MtSampleResult>,
        summary: MtEvaluationSummary,
        report_path: Option<String>,
        report_error: Option<String>,
    },
    Failed(String),
    Cancelled,
}

#[derive(Clone)]
pub struct AsrJob {
    pub reference: PathBuf,
    pub hypothesis: PathBuf,
    pub entities: Option<PathBuf>,
    pub language: AsrLanguage,
    pub output_dir: String,
}

#[derive(Clone)]
pub struct MtJob {
    pub source: Option<PathBuf>,
    pub reference: Option<PathBuf>,
    pub hypothesis: PathBuf,
    pub metrics_bleu: bool,
    pub metrics_chrf: bool,
    pub metrics_chrfpp: bool,
    pub metrics_cometkiwi: bool,
    pub bleu_tokenizer: BleuTokenizer,
    pub cometkiwi_model_dir: String,
    pub cometkiwi_runtime: String,
    pub cometkiwi_license_acknowledged: bool,
    pub output_dir: String,
}

pub fn spawn_asr(
    job: AsrJob,
    cancel: Arc<AtomicBool>,
    sender: mpsc::Sender<WorkerMessage>,
    repaint: egui::Context,
) {
    std::thread::spawn(move || {
        if let Err(message) = run_asr(job, cancel, &sender) {
            let _ = sender.send(WorkerMessage::Failed(message));
        }
        repaint.request_repaint();
    });
}

pub fn spawn_mt(
    job: MtJob,
    cancel: Arc<AtomicBool>,
    sender: mpsc::Sender<WorkerMessage>,
    repaint: egui::Context,
) {
    std::thread::spawn(move || {
        if let Err(message) = run_mt(job, cancel, &sender) {
            let _ = sender.send(WorkerMessage::Failed(message));
        }
        repaint.request_repaint();
    });
}

fn run_asr(
    job: AsrJob,
    cancel: Arc<AtomicBool>,
    sender: &mpsc::Sender<WorkerMessage>,
) -> Result<(), String> {
    let _ = sender.send(WorkerMessage::Progress("正在读取 ASR TXT...".to_owned()));
    let samples =
        read_asr_txt_pair(&job.reference, &job.hypothesis).map_err(|error| error.to_string())?;
    if samples.is_empty() {
        return Err("语料为空，无法评测".to_owned());
    }
    if cancel.load(Ordering::Relaxed) {
        let _ = sender.send(WorkerMessage::Cancelled);
        return Ok(());
    }
    let entities = match job.entities {
        Some(path) => Some(read_entity_lexicon(&path).map_err(|error| error.to_string())?),
        None => None,
    };
    let config = AsrEvaluationConfig {
        language: job.language,
        unit: job.language.unit(),
        normalization: job.language.default_normalization(),
        alignment: AlignmentConfig::default(),
    };
    let _ = sender.send(WorkerMessage::Progress("正在计算 ASR 指标...".to_owned()));
    let (results, summary) = evaluate_asr_samples(&samples, &config, entities.as_deref())
        .map_err(|error| error.to_string())?;
    if cancel.load(Ordering::Relaxed) {
        let _ = sender.send(WorkerMessage::Cancelled);
        return Ok(());
    }

    let report = bench_core::EvaluationReport {
        schema_version: REPORT_SCHEMA_VERSION.to_owned(),
        run: run_metadata("AsrMtBench GUI"),
        config,
        summary: summary.clone(),
        samples: results.clone(),
        diagnostics: Vec::new(),
    };
    let (report_path, report_error) = write_html_report("asr-report", &job.output_dir, |path| {
        write_html(&report, path).map_err(|error| error.to_string())
    });
    let _ = sender.send(WorkerMessage::AsrDone {
        results,
        summary,
        report_path,
        report_error,
    });
    Ok(())
}

fn run_mt(
    job: MtJob,
    cancel: Arc<AtomicBool>,
    sender: &mpsc::Sender<WorkerMessage>,
) -> Result<(), String> {
    if !(job.metrics_bleu || job.metrics_chrf || job.metrics_chrfpp || job.metrics_cometkiwi) {
        return Err("至少选择一个 MT 指标".to_owned());
    }
    let needs_reference = job.metrics_bleu || job.metrics_chrf || job.metrics_chrfpp;
    if needs_reference && job.reference.is_none() {
        return Err("启用 BLEU/chrF/chrF++ 时必须提供参考译文 TXT".to_owned());
    }
    if job.metrics_cometkiwi && job.source.is_none() {
        return Err("启用 COMETKiwi 时必须提供源文 TXT".to_owned());
    }
    let _ = sender.send(WorkerMessage::Progress("正在读取 MT TXT...".to_owned()));
    let samples = read_mt_txt_set(
        job.source.as_deref(),
        job.reference.as_deref(),
        &job.hypothesis,
    )
    .map_err(|error| error.to_string())?;
    if samples.is_empty() {
        return Err("语料为空，无法评测".to_owned());
    }
    if cancel.load(Ordering::Relaxed) {
        let _ = sender.send(WorkerMessage::Cancelled);
        return Ok(());
    }
    let config = MtEvaluationConfig {
        bleu: job.metrics_bleu.then(|| BleuConfig {
            tokenizer: job.bleu_tokenizer,
            smoothing: BleuSmoothing::Exp,
            ..BleuConfig::default()
        }),
        chrf: job.metrics_chrf.then(ChrfConfig::default),
        chrfpp: job.metrics_chrfpp.then(|| ChrfConfig {
            word_order: 2,
            ..ChrfConfig::default()
        }),
        cometkiwi: job.metrics_cometkiwi.then(|| CometKiwiConfig {
            model_dir: job.cometkiwi_model_dir,
            runtime_executable: job.cometkiwi_runtime,
            expected_runtime_version: None,
            startup_timeout_ms: 30_000,
            batch_timeout_ms: 120_000,
            license_acknowledged: job.cometkiwi_license_acknowledged,
        }),
    };
    let _ = sender.send(WorkerMessage::Progress("正在计算 MT 指标...".to_owned()));
    let (results, summary) =
        evaluate_mt_samples(&samples, &config).map_err(|error| error.to_string())?;
    if cancel.load(Ordering::Relaxed) {
        let _ = sender.send(WorkerMessage::Cancelled);
        return Ok(());
    }
    let report = bench_core::MtEvaluationReport {
        schema_version: REPORT_SCHEMA_VERSION.to_owned(),
        run: run_metadata("AsrMtBench GUI"),
        config,
        summary: summary.clone(),
        samples: results.clone(),
        diagnostics: Vec::new(),
    };
    let (report_path, report_error) = write_html_report("mt-report", &job.output_dir, |path| {
        write_mt_html(&report, path).map_err(|error| error.to_string())
    });
    let _ = sender.send(WorkerMessage::MtDone {
        results,
        summary,
        report_path,
        report_error,
    });
    Ok(())
}

fn write_html_report(
    prefix: &str,
    output_dir: &str,
    write: impl FnOnce(&Path) -> Result<(), String>,
) -> (Option<String>, Option<String>) {
    let dir = resolve_output_dir(output_dir);
    if let Err(error) = std::fs::create_dir_all(&dir) {
        return (
            None,
            Some(format!("无法创建输出目录 {}: {error}", dir.display())),
        );
    }
    let path = dir.join(timestamp_name(prefix));
    match write(&path) {
        Ok(()) => (
            Some(path.canonicalize().unwrap_or(path).display().to_string()),
            None,
        ),
        Err(error) => (None, Some(error)),
    }
}

fn resolve_output_dir(user: &str) -> PathBuf {
    let trimmed = user.trim();
    if trimmed.is_empty() {
        PathBuf::from("reports")
    } else {
        PathBuf::from(trimmed)
    }
}

fn timestamp_name(prefix: &str) -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();
    format!("{prefix}-{secs}.html")
}

fn run_metadata(application: &str) -> RunMetadata {
    RunMetadata {
        application: application.to_owned(),
        application_version: env!("CARGO_PKG_VERSION").to_owned(),
        generated_at_unix_seconds: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or_default(),
        platform: std::env::consts::OS.to_owned(),
    }
}
