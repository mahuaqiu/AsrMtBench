use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

use bench_core::{
    MetricMetadata, SemanticSample, SemanticScore, ValidationIssue, ValidationReport,
    ValidationSeverity,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const MODEL_LICENSE: &str = "CC BY-NC-SA 4.0";

#[derive(Debug, Error)]
pub enum MarianError {
    #[error("模型目录不存在：{0}")]
    MissingModelDirectory(PathBuf),
    #[error("Marian 运行时不存在：{0}")]
    MissingRuntime(PathBuf),
    #[error("模型目录读取失败：{0}")]
    ModelRead(#[from] std::io::Error),
    #[error("模型目录没有可验证文件：{0}")]
    EmptyModelDirectory(PathBuf),
    #[error("运行时启动失败：{0}")]
    Spawn(String),
    #[error("运行时在超时后仍未退出：{timeout_ms} ms")]
    Timeout { timeout_ms: u64 },
    #[error("运行时退出码异常：{0:?}，stderr：{1}")]
    RuntimeExit(Option<i32>, String),
    #[error("运行时输出解析失败：{0}")]
    Protocol(String),
    #[error("分数越界：{score}，期望范围为 0 到 1")]
    ScoreOutOfRange { score: f64 },
    #[error("输出 ID 与输入不一致：期望 {expected}，实际 {actual}")]
    IdMismatch { expected: String, actual: String },
}

pub trait SemanticMetricProvider: Send + Sync {
    fn metadata(&self) -> Result<MetricMetadata, MarianError>;
    fn validate(&self) -> Result<ValidationReport, MarianError>;
    fn score_batch(&self, samples: &[SemanticSample]) -> Result<Vec<SemanticScore>, MarianError>;
}

#[derive(Debug, Clone)]
pub struct MarianProvider {
    runtime: PathBuf,
    model_dir: PathBuf,
    startup_timeout: Duration,
    batch_timeout: Duration,
    metadata: MetricMetadata,
}

#[derive(Debug, Serialize)]
struct RuntimeRequest<'a> {
    id: &'a str,
    source: &'a str,
    hypothesis: &'a str,
}

#[derive(Debug, Deserialize)]
struct RuntimeResponse {
    id: String,
    score: f64,
}

impl MarianProvider {
    pub fn new(
        runtime: impl Into<PathBuf>,
        model_dir: impl Into<PathBuf>,
        startup_timeout: Duration,
        batch_timeout: Duration,
    ) -> Self {
        Self {
            runtime: runtime.into(),
            model_dir: model_dir.into(),
            startup_timeout,
            batch_timeout,
            metadata: MetricMetadata {
                name: "Unbabel/wmt22-cometkiwi-da-marian".to_owned(),
                version: "experimental-marian-adapter".to_owned(),
                model_revision: None,
                model_hash: None,
                license: Some(MODEL_LICENSE.to_owned()),
                validated: false,
            },
        }
    }

    pub fn with_metadata(mut self, revision: Option<String>, hash: Option<String>) -> Self {
        self.metadata.model_revision = revision;
        self.metadata.model_hash = hash;
        self
    }

    pub fn model_manifest(&self) -> Result<BTreeMap<String, String>, MarianError> {
        let files = model_files(&self.model_dir)?;
        let mut manifest = BTreeMap::new();
        for file in files {
            manifest.insert(file.display().to_string(), sha256_file(&file)?);
        }
        Ok(manifest)
    }
}

impl SemanticMetricProvider for MarianProvider {
    fn metadata(&self) -> Result<MetricMetadata, MarianError> {
        let mut metadata = self.metadata.clone();
        metadata.model_hash = Some(combined_model_hash(&self.model_dir)?);
        Ok(metadata)
    }

    fn validate(&self) -> Result<ValidationReport, MarianError> {
        let mut issues = Vec::new();
        let mut files = Vec::new();
        if !self.model_dir.is_dir() {
            issues.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                message: format!("模型目录不存在：{}", self.model_dir.display()),
            });
        } else {
            match model_files(&self.model_dir) {
                Ok(model_files) => {
                    files = model_files
                        .iter()
                        .map(|path| path.display().to_string())
                        .collect()
                }
                Err(error) => issues.push(ValidationIssue {
                    severity: ValidationSeverity::Error,
                    message: error.to_string(),
                }),
            }
        }
        if !self.runtime.is_file() {
            issues.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                message: format!("Marian 运行时不存在：{}", self.runtime.display()),
            });
        }
        issues.push(ValidationIssue {
            severity: ValidationSeverity::Warning,
            message: "尚未完成官方 wmt22-cometkiwi-da-marian 分数对比，当前适配器保持实验性状态"
                .to_owned(),
        });
        Ok(ValidationReport {
            valid: issues
                .iter()
                .all(|issue| issue.severity != ValidationSeverity::Error),
            issues,
            files,
        })
    }

    fn score_batch(&self, samples: &[SemanticSample]) -> Result<Vec<SemanticScore>, MarianError> {
        if samples.is_empty() {
            return Ok(Vec::new());
        }
        let validation = self.validate()?;
        if !validation.valid {
            return Err(MarianError::MissingModelDirectory(self.model_dir.clone()));
        }
        let mut child = Command::new(&self.runtime)
            .arg("--model-dir")
            .arg(&self.model_dir)
            .arg("--input-format")
            .arg("jsonl")
            .arg("--output-format")
            .arg("jsonl")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| MarianError::Spawn(error.to_string()))?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| MarianError::Spawn("无法获取运行时 stdin".to_owned()))?;
        for sample in samples {
            serde_json::to_writer(
                &mut stdin,
                &RuntimeRequest {
                    id: &sample.id,
                    source: &sample.source,
                    hypothesis: &sample.hypothesis,
                },
            )
            .map_err(|error| MarianError::Protocol(error.to_string()))?;
            stdin.write_all(b"\n").map_err(MarianError::ModelRead)?;
        }
        drop(stdin);
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| MarianError::Spawn("无法获取运行时 stdout".to_owned()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| MarianError::Spawn("无法获取运行时 stderr".to_owned()))?;
        let (out_tx, out_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let output = BufReader::new(stdout)
                .lines()
                .collect::<Result<Vec<_>, _>>();
            let _ = out_tx.send(output);
        });
        let (err_tx, err_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let output = BufReader::new(stderr)
                .lines()
                .collect::<Result<Vec<_>, _>>();
            let _ = err_tx.send(output);
        });
        let deadline = Instant::now() + self.startup_timeout.max(self.batch_timeout);
        loop {
            if let Some(status) = child.try_wait().map_err(MarianError::ModelRead)? {
                let lines = out_rx
                    .recv_timeout(Duration::from_secs(1))
                    .map_err(|_| MarianError::Protocol("等待 stdout 超时".to_owned()))?
                    .map_err(MarianError::ModelRead)?;
                let error_lines = err_rx
                    .recv_timeout(Duration::from_secs(1))
                    .ok()
                    .and_then(Result::ok)
                    .unwrap_or_default();
                if !status.success() {
                    return Err(MarianError::RuntimeExit(
                        status.code(),
                        error_lines.join("\n"),
                    ));
                }
                return parse_scores(samples, &lines);
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err(MarianError::Timeout {
                    timeout_ms: self.startup_timeout.max(self.batch_timeout).as_millis() as u64,
                });
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn parse_scores(
    samples: &[SemanticSample],
    lines: &[String],
) -> Result<Vec<SemanticScore>, MarianError> {
    if lines.len() != samples.len() {
        return Err(MarianError::Protocol(format!(
            "输出条数 {} 与输入条数 {} 不一致",
            lines.len(),
            samples.len()
        )));
    }
    let mut scores = Vec::with_capacity(lines.len());
    for (sample, line) in samples.iter().zip(lines) {
        let response: RuntimeResponse =
            serde_json::from_str(line).map_err(|error| MarianError::Protocol(error.to_string()))?;
        if response.id != sample.id {
            return Err(MarianError::IdMismatch {
                expected: sample.id.clone(),
                actual: response.id,
            });
        }
        if !(0.0..=1.0).contains(&response.score) || !response.score.is_finite() {
            return Err(MarianError::ScoreOutOfRange {
                score: response.score,
            });
        }
        scores.push(SemanticScore {
            id: sample.id.clone(),
            score: response.score,
        });
    }
    Ok(scores)
}

fn model_files(model_dir: &Path) -> Result<Vec<PathBuf>, MarianError> {
    if !model_dir.is_dir() {
        return Err(MarianError::MissingModelDirectory(model_dir.to_owned()));
    }
    let mut files = fs::read_dir(model_dir)
        .map_err(MarianError::ModelRead)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    files.sort();
    if files.is_empty() {
        return Err(MarianError::EmptyModelDirectory(model_dir.to_owned()));
    }
    Ok(files)
}

fn sha256_file(path: &Path) -> Result<String, MarianError> {
    let mut file = File::open(path).map_err(MarianError::ModelRead)?;
    let mut digest = Sha256::new();
    std::io::copy(&mut file, &mut digest).map_err(MarianError::ModelRead)?;
    Ok(format!("{:x}", digest.finalize()))
}

fn combined_model_hash(model_dir: &Path) -> Result<String, MarianError> {
    let manifest = model_files(model_dir)?
        .into_iter()
        .map(|path| {
            Ok((
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                sha256_file(&path)?,
            ))
        })
        .collect::<Result<Vec<_>, MarianError>>()?;
    let mut digest = Sha256::new();
    for (name, hash) in manifest {
        digest.update(name.as_bytes());
        digest.update(hash.as_bytes());
    }
    Ok(format!("{:x}", digest.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, remove_dir_all, write};

    fn temporary_directory(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("asrmtbench-marian-{name}-{}", std::process::id()));
        let _ = remove_dir_all(&path);
        create_dir_all(&path).expect("应能创建临时目录");
        path
    }

    fn sample_batch() -> Vec<SemanticSample> {
        vec![
            SemanticSample {
                id: "1".to_owned(),
                source: "source 1".to_owned(),
                hypothesis: "hypothesis 1".to_owned(),
            },
            SemanticSample {
                id: "2".to_owned(),
                source: "source 2".to_owned(),
                hypothesis: "hypothesis 2".to_owned(),
            },
        ]
    }
    #[test]
    fn 缺失模型目录验证为失败() {
        let provider = MarianProvider::new(
            "missing-runtime.exe",
            "missing-model",
            Duration::from_millis(10),
            Duration::from_millis(10),
        );
        let report = provider.validate().expect("验证应返回报告");
        assert!(!report.valid);
        assert!(
            report
                .issues
                .iter()
                .any(|issue| issue.severity == ValidationSeverity::Error)
        );
    }

    #[test]
    fn 输出分数范围检查() {
        let samples = vec![SemanticSample {
            id: "1".to_owned(),
            source: "a".to_owned(),
            hypothesis: "b".to_owned(),
        }];
        let error = parse_scores(&samples, &[r#"{"id":"1","score":1.2}"#.to_owned()])
            .expect_err("越界分数应失败");
        assert!(matches!(error, MarianError::ScoreOutOfRange { .. }));
    }

    #[test]
    fn 空模型目录验证为失败() {
        let directory = temporary_directory("empty");
        let provider = MarianProvider::new(
            directory.join("runtime.exe"),
            &directory,
            Duration::from_millis(10),
            Duration::from_millis(10),
        );
        let report = provider.validate().expect("验证应返回报告");
        assert!(!report.valid);
        assert!(
            report
                .issues
                .iter()
                .any(|issue| issue.message.contains("没有可验证文件"))
        );
        remove_dir_all(directory).expect("应能清理临时目录");
    }

    #[test]
    fn 缺失运行时验证为失败() {
        let directory = temporary_directory("runtime");
        write(directory.join("model.bin"), b"model").expect("应能写入模型占位文件");
        let provider = MarianProvider::new(
            directory.join("missing-runtime.exe"),
            &directory,
            Duration::from_millis(10),
            Duration::from_millis(10),
        );
        let report = provider.validate().expect("验证应返回报告");
        assert!(!report.valid);
        assert!(
            report
                .issues
                .iter()
                .any(|issue| issue.message.contains("运行时不存在"))
        );
        remove_dir_all(directory).expect("应能清理临时目录");
    }

    #[test]
    fn 输出条数不一致时失败() {
        let error = parse_scores(&sample_batch(), &[r#"{"id":"1","score":0.5}"#.to_owned()])
            .expect_err("输出条数不一致应失败");
        assert!(matches!(error, MarianError::Protocol(message) if message.contains("输出条数")));
    }

    #[test]
    fn 输出顺序不一致时失败() {
        let lines = vec![
            r#"{"id":"2","score":0.5}"#.to_owned(),
            r#"{"id":"1","score":0.5}"#.to_owned(),
        ];
        let error = parse_scores(&sample_batch(), &lines).expect_err("输出 ID 顺序不一致应失败");
        assert!(
            matches!(error, MarianError::IdMismatch { expected, actual } if expected == "1" && actual == "2")
        );
    }

    #[test]
    fn 非数值分数时失败() {
        let samples = vec![SemanticSample {
            id: "1".to_owned(),
            source: "a".to_owned(),
            hypothesis: "b".to_owned(),
        }];
        let error = parse_scores(&samples, &[r#"{"id":"1","score":"bad"}"#.to_owned()])
            .expect_err("非数值分数应失败");
        assert!(matches!(error, MarianError::Protocol(_)));
    }
}
