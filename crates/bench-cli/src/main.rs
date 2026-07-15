use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail};
use bench_asr::evaluate_samples;
use bench_core::{
    AsrEvaluationConfig, AsrSample, AsrUnit, Diagnostic, DiagnosticSeverity, EvaluationReport,
    REPORT_SCHEMA_VERSION, RunMetadata,
};
use bench_core::{
    BleuConfig, BleuSmoothing, BleuTokenizer, ChrfConfig, CometKiwiConfig, MtEvaluationConfig,
    MtEvaluationReport,
};
use bench_io::{read_asr_csv, read_asr_jsonl, read_asr_txt_pair, read_mt_csv, read_mt_jsonl};
use bench_mt::evaluate_samples as evaluate_mt_samples;
use bench_report::{write_csv, write_html, write_json, write_mt_csv, write_mt_html, write_mt_json};
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(name = "asrmtbench", version, about = "ASR/MT 本地评测工具")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// 评测 ASR 文本并输出 CER/WER 和编辑对齐
    Asr {
        /// 批量输入文件，支持 CSV 和 JSONL
        #[arg(long, conflicts_with_all = ["reference", "hypothesis"])]
        input: Option<PathBuf>,
        /// 标准文本文件，每行一条
        #[arg(long, requires = "hypothesis")]
        reference: Option<PathBuf>,
        /// ASR 识别文本文件，每行一条
        #[arg(long, requires = "reference")]
        hypothesis: Option<PathBuf>,
        /// 评测单位
        #[arg(long, value_enum, default_value = "char")]
        unit: UnitArg,
        /// 输出文件；不指定时将 JSON 写入标准输出
        #[arg(long)]
        output: Option<PathBuf>,
        /// 输出格式；未指定时根据输出文件扩展名推断
        #[arg(long, value_enum)]
        format: Option<OutputFormat>,
        /// 统一转换为小写
        #[arg(long)]
        lowercase: bool,
        /// 保留空格，不在正规化阶段忽略空格
        #[arg(long)]
        keep_spaces: bool,
        /// 移除 Unicode 标点
        #[arg(long)]
        remove_punctuation: bool,
    },
    /// 评测机器翻译并输出 BLEU、chrF、chrF++ 和 COMETKiwi
    Mt {
        /// 批量输入文件，支持 CSV 和 JSONL
        #[arg(long)]
        input: PathBuf,
        /// 启用指标，逗号分隔：bleu,chrf,chrfpp,cometkiwi
        #[arg(long, default_value = "bleu,chrf")]
        metrics: String,
        /// BLEU tokenizer
        #[arg(long, value_enum, default_value = "none")]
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
enum UnitArg {
    Char,
    Word,
    Grapheme,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum OutputFormat {
    Json,
    Csv,
    Html,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Mt {
            input,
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
            input,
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
            input,
            reference,
            hypothesis,
            unit,
            output,
            format,
            lowercase,
            keep_spaces,
            remove_punctuation,
        } => run_asr(
            input,
            reference,
            hypothesis,
            unit,
            output,
            format,
            lowercase,
            keep_spaces,
            remove_punctuation,
        ),
    }
}

fn run_mt(
    input: PathBuf,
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
    let extension = input
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let samples = match extension.as_str() {
        "csv" => read_mt_csv(&input).context("读取 MT CSV 输入失败")?,
        "jsonl" | "ndjson" => read_mt_jsonl(&input).context("读取 MT JSONL 输入失败")?,
        _ => bail!(
            "不支持的 MT 输入扩展名：{}，请使用 CSV 或 JSONL",
            input.display()
        ),
    };
    let enabled = metrics
        .split(',')
        .map(|metric| metric.trim().to_ascii_lowercase())
        .collect::<Vec<_>>();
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
            OutputFormat::Csv => write_mt_csv(&report, &path),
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
    input: Option<PathBuf>,
    reference: Option<PathBuf>,
    hypothesis: Option<PathBuf>,
    unit: UnitArg,
    output: Option<PathBuf>,
    format: Option<OutputFormat>,
    lowercase: bool,
    keep_spaces: bool,
    remove_punctuation: bool,
) -> Result<()> {
    let samples = load_samples(
        input.as_deref(),
        reference.as_deref(),
        hypothesis.as_deref(),
    )?;
    let mut config = AsrEvaluationConfig {
        unit: unit.into(),
        ..AsrEvaluationConfig::default()
    };
    config.normalization.lowercase = lowercase;
    config.normalization.ignore_spaces = !keep_spaces;
    config.normalization.remove_punctuation = remove_punctuation;
    let (results, summary) =
        evaluate_samples(&samples, &config, None).context("ASR 评测失败")?;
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
            OutputFormat::Csv => write_csv(&report, &path),
            OutputFormat::Html => write_html(&report, &path),
        }
        .with_context(|| format!("写入报告失败：{}", path.display()))?;
        print_summary(&report);
    } else {
        println!("{}", serde_json::to_string_pretty(&report)?);
    }
    Ok(())
}

fn load_samples(
    input: Option<&Path>,
    reference: Option<&Path>,
    hypothesis: Option<&Path>,
) -> Result<Vec<AsrSample>> {
    if let Some(input) = input {
        let extension = input
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        return match extension.as_str() {
            "csv" => read_asr_csv(input).context("读取 CSV 输入失败"),
            "jsonl" | "ndjson" => read_asr_jsonl(input).context("读取 JSONL 输入失败"),
            _ => bail!(
                "不支持的输入文件扩展名：{}，请使用 CSV 或 JSONL",
                input.display()
            ),
        };
    }
    match (reference, hypothesis) {
        (Some(reference), Some(hypothesis)) => {
            read_asr_txt_pair(reference, hypothesis).context("读取双 TXT 输入失败")
        }
        _ => bail!("必须提供 --input，或同时提供 --reference 和 --hypothesis"),
    }
}

fn format_from_path(path: &Path) -> Option<OutputFormat> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "json" => Some(OutputFormat::Json),
        "csv" => Some(OutputFormat::Csv),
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
    eprintln!(
        "完成：{} 条样本，错误率 {}，C={} S={} D={} I={}",
        report.summary.total_samples,
        rate,
        report.summary.correct,
        report.summary.substitutions,
        report.summary.deletions,
        report.summary.insertions
    );
}

impl From<UnitArg> for AsrUnit {
    fn from(value: UnitArg) -> Self {
        match value {
            UnitArg::Char => Self::Character,
            UnitArg::Word => Self::Word,
            UnitArg::Grapheme => Self::Grapheme,
        }
    }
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
