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
use bench_io::{read_asr_csv, read_asr_jsonl, read_asr_txt_pair};
use bench_report::{write_csv, write_html, write_json};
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
    let (results, summary) = evaluate_samples(&samples, &config).context("ASR 评测失败")?;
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
