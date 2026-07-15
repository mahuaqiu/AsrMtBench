use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail};
use bench_asr::evaluate_samples;
use bench_core::{
    AlignmentConfig, AsrEvaluationConfig, AsrLanguage, Diagnostic, DiagnosticSeverity,
    EvaluationReport, REPORT_SCHEMA_VERSION, RunMetadata,
};
use bench_core::{
    BleuConfig, BleuSmoothing, BleuTokenizer, ChrfConfig, CometKiwiConfig, MtEvaluationConfig,
    MtEvaluationReport,
};
use bench_io::{read_asr_txt_pair, read_entity_lexicon, read_mt_txt_set};
use bench_mt::evaluate_samples as evaluate_mt_samples;
use bench_report::{write_html, write_json, write_mt_html, write_mt_json};
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(name = "asrmtbench", version, about = "ASR/MT 本地评测工具")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// 评测 ASR 文本并输出 CER/WER、SER 与可选实体指标
    Asr {
        /// 标准文本文件，每行一条
        #[arg(long)]
        reference: PathBuf,
        /// ASR 识别文本文件，每行一条
        #[arg(long)]
        hypothesis: PathBuf,
        /// 评测语言（决定切分单位与默认正规化）
        #[arg(long, value_enum, default_value = "chinese")]
        language: LanguageArg,
        /// 实体词典 TXT（每行一个实体，可选）
        #[arg(long)]
        entities: Option<PathBuf>,
        /// 输出文件；不指定时将 JSON 写入标准输出
        #[arg(long)]
        output: Option<PathBuf>,
        /// 输出格式；未指定时根据输出文件扩展名推断
        #[arg(long, value_enum)]
        format: Option<OutputFormat>,
        /// 覆盖默认正规化：统一转换为小写
        #[arg(long)]
        lowercase: bool,
        /// 覆盖默认正规化：保留空格，不在正规化阶段忽略空格
        #[arg(long)]
        keep_spaces: bool,
        /// 覆盖默认正规化：移除 Unicode 标点
        #[arg(long)]
        remove_punctuation: bool,
    },
    /// 评测机器翻译并输出 BLEU、chrF、chrF++ 和 COMETKiwi
    Mt {
        /// 源文 TXT，每行一条（COMETKiwi 需要）
        #[arg(long)]
        source: Option<PathBuf>,
        /// 参考译文 TXT，每行一条（BLEU/chrF/chrF++ 需要）
        #[arg(long)]
        reference: Option<PathBuf>,
        /// 待评译文 TXT，每行一条
        #[arg(long)]
        hypothesis: PathBuf,
        /// 启用指标，逗号分隔：bleu,chrf,chrfpp,cometkiwi
        #[arg(long, default_value = "bleu,chrf")]
        metrics: String,
        /// BLEU tokenizer（中文推荐 zh，英文推荐 13a；默认 zh，避免中文整词被 none 切成 0 分）
        #[arg(long, value_enum, default_value = "zh")]
        bleu_tokenizer: BleuTokenizerArg,
        /// BLEU 平滑
        #[arg(long, value_enum, default_value = "exp")]
        bleu_smoothing: BleuSmoothingArg,
        /// BLEU 使用有效阶数
        #[arg(long)]
        effective_order: bool,
        /// 统一转换为小写
        #[arg(long)]
        lowercase: bool,
        /// 输出文件；不指定时将 JSON 写入标准输出
        #[arg(long)]
        output: Option<PathBuf>,
        /// 输出格式；未指定时根据输出文件扩展名推断
        #[arg(long, value_enum)]
        format: Option<OutputFormat>,
        /// COMETKiwi 本地模型目录
        #[arg(long)]
        model_dir: Option<PathBuf>,
        /// Marian 运行时可执行文件
        #[arg(long)]
        runtime: Option<PathBuf>,
        /// 启动超时（毫秒）
        #[arg(long, default_value_t = 30000)]
        startup_timeout_ms: u64,
        /// 批次超时（毫秒）
        #[arg(long, default_value_t = 120000)]
        batch_timeout_ms: u64,
        /// 确认已阅读 COMETKiwi 模型许可证
        #[arg(long)]
        accept_cometkiwi_license: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum LanguageArg {
    Chinese,
    English,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum BleuTokenizerArg {
    None,
    ThirteenA,
    Zh,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum BleuSmoothingArg {
    None,
    Exp,
    Floor,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum OutputFormat {
    Json,
    Html,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Mt {
            source,
            reference,
            hypothesis,
            metrics,
            bleu_tokenizer,
            bleu_smoothing,
            effective_order,
            lowercase,
            output,
            format,
            model_dir,
            runtime,
            startup_timeout_ms,
            batch_timeout_ms,
            accept_cometkiwi_license,
        } => run_mt(
            source,
            reference,
            hypothesis,
            metrics,
            bleu_tokenizer,
            bleu_smoothing,
            effective_order,
            lowercase,
            output,
            format,
            model_dir,
            runtime,
            startup_timeout_ms,
            batch_timeout_ms,
            accept_cometkiwi_license,
        ),
        Command::Asr {
            reference,
            hypothesis,
            language,
            entities,
            output,
            format,
            lowercase,
            keep_spaces,
            remove_punctuation,
        } => run_asr(
            reference,
            hypothesis,
            language,
            entities,
            output,
            format,
            lowercase,
            keep_spaces,
            remove_punctuation,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn run_mt(
    source: Option<PathBuf>,
    reference: Option<PathBuf>,
    hypothesis: PathBuf,
    metrics: String,
    bleu_tokenizer: BleuTokenizerArg,
    bleu_smoothing: BleuSmoothingArg,
    effective_order: bool,
    lowercase: bool,
    output: Option<PathBuf>,
    format: Option<OutputFormat>,
    model_dir: Option<PathBuf>,
    runtime: Option<PathBuf>,
    startup_timeout_ms: u64,
    batch_timeout_ms: u64,
    accept_cometkiwi_license: bool,
) -> Result<()> {
    let enabled = metrics
        .split(',')
        .map(|metric| metric.trim().to_ascii_lowercase())
        .filter(|metric| !metric.is_empty())
        .collect::<Vec<_>>();
    if enabled.is_empty() {
        bail!("至少启用一个 MT 指标：bleu、chrf、chrfpp 或 cometkiwi");
    }

    let wants_ref = enabled
        .iter()
        .any(|metric| matches!(metric.as_str(), "bleu" | "chrf" | "chrfpp"));
    let wants_source = enabled.iter().any(|metric| metric == "cometkiwi");

    if wants_ref && reference.is_none() {
        bail!("启用 BLEU/chrF/chrF++ 时必须提供 --reference TXT");
    }
    if wants_source && source.is_none() {
        bail!("启用 COMETKiwi 时必须提供 --source TXT");
    }

    let samples = read_mt_txt_set(source.as_deref(), reference.as_deref(), &hypothesis)
        .context("读取 MT TXT 输入失败")?;

    let config = MtEvaluationConfig {
        bleu: enabled
            .iter()
            .any(|metric| metric == "bleu")
            .then(|| BleuConfig {
                tokenizer: bleu_tokenizer.into(),
                smoothing: bleu_smoothing.into(),
                effective_order,
                lowercase,
                ..BleuConfig::default()
            }),
        chrf: enabled
            .iter()
            .any(|metric| metric == "chrf")
            .then(|| ChrfConfig {
                lowercase,
                ..ChrfConfig::default()
            }),
        chrfpp: enabled
            .iter()
            .any(|metric| metric == "chrfpp")
            .then(|| ChrfConfig {
                word_order: 2,
                lowercase,
                ..ChrfConfig::default()
            }),
        cometkiwi: enabled
            .iter()
            .any(|metric| metric == "cometkiwi")
            .then(|| CometKiwiConfig {
                model_dir: model_dir
                    .as_deref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default(),
                runtime_executable: runtime
                    .map(|path| path.display().to_string())
                    .unwrap_or_default(),
                expected_runtime_version: None,
                startup_timeout_ms,
                batch_timeout_ms,
                license_acknowledged: accept_cometkiwi_license,
            }),
    };
    if config.bleu.is_none()
        && config.chrf.is_none()
        && config.chrfpp.is_none()
        && config.cometkiwi.is_none()
    {
        bail!("至少启用一个 MT 指标：bleu、chrf、chrfpp 或 cometkiwi");
    }

    let (results, summary) = evaluate_mt_samples(&samples, &config).context("MT 评测失败")?;
    let report = MtEvaluationReport {
        schema_version: REPORT_SCHEMA_VERSION.to_owned(),
        run: RunMetadata {
            application: "AsrMtBench".to_owned(),
            application_version: env!("CARGO_PKG_VERSION").to_owned(),
            generated_at_unix_seconds: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .context("系统时间早于 Unix 纪元")?
                .as_secs(),
            platform: std::env::consts::OS.to_owned(),
        },
        config,
        summary,
        samples: results,
        diagnostics: Vec::new(),
    };
    let output_format = format
        .or_else(|| output.as_deref().and_then(format_from_path))
        .unwrap_or(OutputFormat::Json);
    if let Some(path) = output {
        match output_format {
            OutputFormat::Json => write_mt_json(&report, &path),
            OutputFormat::Html => write_mt_html(&report, &path),
        }
        .with_context(|| format!("写入 MT 报告失败：{}", path.display()))?;
        eprintln!(
            "完成：{} 条样本，BLEU={}，chrF={}，chrF++={}，COMETKiwi={}",
            report.summary.total_samples,
            format_metric(report.summary.bleu),
            format_metric(report.summary.chrf),
            format_metric(report.summary.chrfpp),
            format_metric(report.summary.cometkiwi),
        );
    } else {
        println!("{}", serde_json::to_string_pretty(&report)?);
    }
    Ok(())
}

fn format_metric(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.4}"))
        .unwrap_or_else(|| "N/A".to_owned())
}

#[allow(clippy::too_many_arguments)]
fn run_asr(
    reference: PathBuf,
    hypothesis: PathBuf,
    language_arg: LanguageArg,
    entities_path: Option<PathBuf>,
    output: Option<PathBuf>,
    format: Option<OutputFormat>,
    lowercase: bool,
    keep_spaces: bool,
    remove_punctuation: bool,
) -> Result<()> {
    let samples = read_asr_txt_pair(&reference, &hypothesis).context("读取双 TXT 输入失败")?;

    let language = match language_arg {
        LanguageArg::Chinese => AsrLanguage::Chinese,
        LanguageArg::English => AsrLanguage::English,
    };
    let mut config = AsrEvaluationConfig {
        language,
        unit: language.unit(),
        normalization: language.default_normalization(),
        alignment: AlignmentConfig::default(),
    };
    // 显式 flag 覆盖语言默认正规化
    if lowercase {
        config.normalization.lowercase = true;
    }
    if keep_spaces {
        config.normalization.ignore_spaces = false;
    }
    if remove_punctuation {
        config.normalization.remove_punctuation = true;
    }

    let entities = match entities_path {
        Some(path) => Some(
            read_entity_lexicon(&path)
                .with_context(|| format!("读取实体词典失败：{}", path.display()))?,
        ),
        None => None,
    };

    let (results, summary) =
        evaluate_samples(&samples, &config, entities.as_deref()).context("ASR 评测失败")?;
    let diagnostics = results
        .iter()
        .filter(|result| result.reference_units == 0 && result.hypothesis_units > 0)
        .map(|result| Diagnostic {
            severity: DiagnosticSeverity::Warning,
            sample_id: Some(result.id.clone()),
            message: "标准文本为空，错误率显示为 N/A；插入数仍计入统计".to_owned(),
        })
        .collect();
    let report = EvaluationReport {
        schema_version: REPORT_SCHEMA_VERSION.to_owned(),
        run: RunMetadata {
            application: "AsrMtBench".to_owned(),
            application_version: env!("CARGO_PKG_VERSION").to_owned(),
            generated_at_unix_seconds: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .context("系统时间早于 Unix 纪元")?
                .as_secs(),
            platform: std::env::consts::OS.to_owned(),
        },
        config,
        summary,
        samples: results,
        diagnostics,
    };
    let output_format = format
        .or_else(|| output.as_deref().and_then(format_from_path))
        .unwrap_or(OutputFormat::Json);
    if let Some(path) = output {
        match output_format {
            OutputFormat::Json => write_json(&report, &path),
            OutputFormat::Html => write_html(&report, &path),
        }
        .with_context(|| format!("写入报告失败：{}", path.display()))?;
        print_summary(&report);
    } else {
        println!("{}", serde_json::to_string_pretty(&report)?);
    }
    Ok(())
}

fn format_from_path(path: &Path) -> Option<OutputFormat> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "json" => Some(OutputFormat::Json),
        "html" | "htm" => Some(OutputFormat::Html),
        _ => None,
    }
}

fn print_summary(report: &EvaluationReport) {
    let rate = report
        .summary
        .error_rate
        .map(|value| format!("{:.2}%", value * 100.0))
        .unwrap_or_else(|| "N/A".to_owned());
    let ser = report
        .summary
        .sentence_error_rate
        .map(|value| format!("{:.2}%", value * 100.0))
        .unwrap_or_else(|| "N/A".to_owned());
    let entity_f1 = report
        .summary
        .entity
        .as_ref()
        .and_then(|entity| entity.f1)
        .map(|value| format!("{value:.3}"))
        .unwrap_or_else(|| "—".to_owned());
    eprintln!(
        "完成：{} 句，{} {}，SER {}，实体 F1 {}，{} {}，正确={} 替换={} 漏识={} 多识={}",
        report.summary.total_samples,
        report.config.language.error_rate_label(),
        rate,
        ser,
        entity_f1,
        report.config.language.units_label(),
        report.summary.total_reference_units,
        report.summary.correct,
        report.summary.substitutions,
        report.summary.deletions,
        report.summary.insertions
    );
}

impl From<BleuTokenizerArg> for BleuTokenizer {
    fn from(value: BleuTokenizerArg) -> Self {
        match value {
            BleuTokenizerArg::None => Self::None,
            BleuTokenizerArg::ThirteenA => Self::ThirteenA,
            BleuTokenizerArg::Zh => Self::Zh,
        }
    }
}

impl From<BleuSmoothingArg> for BleuSmoothing {
    fn from(value: BleuSmoothingArg) -> Self {
        match value {
            BleuSmoothingArg::None => Self::None,
            BleuSmoothingArg::Exp => Self::Exp,
            BleuSmoothingArg::Floor => Self::Floor,
        }
    }
}
