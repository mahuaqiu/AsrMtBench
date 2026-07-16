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
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const MODEL_LICENSE: &str = "CC BY-NC-SA 4.0";
pub const MODEL_DIRECTORY_NAME: &str = "wmt22-cometkiwi-da-marian";
pub const RUNTIME_EXECUTABLE_NAME: &str = "marian.exe";
pub const OPENBLAS_DLL_NAME: &str = "libopenblas.dll";

#[derive(Debug, Error)]
pub enum MarianError {
    #[error("模型目录不存在：{0}")]
    MissingModelDirectory(PathBuf),
    #[error("Marian 运行时不存在：{0}")]
    MissingRuntime(PathBuf),
    #[error("Marian 运行时依赖不存在：{0}")]
    MissingRuntimeDependency(PathBuf),
    #[error("模型文件不存在：{0}")]
    MissingModelFile(PathBuf),
    #[error("模型词表不存在：{0}")]
    MissingVocabulary(PathBuf),
    #[error("COMETKiwi 资源校验失败：{0}")]
    Validation(String),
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

impl MarianProvider {
    pub fn from_application_directory(
        startup_timeout: Duration,
        batch_timeout: Duration,
    ) -> Result<Self, MarianError> {
        let executable = std::env::current_exe()
            .map_err(|error| MarianError::Validation(format!("无法确定程序所在目录：{error}")))?;
        let application_directory = executable.parent().ok_or_else(|| {
            MarianError::Validation(format!("程序路径没有父目录：{}", executable.display()))
        })?;
        let model_dir = application_directory.join(MODEL_DIRECTORY_NAME);
        let runtime = application_directory.join(RUNTIME_EXECUTABLE_NAME);
        let runtime_dependency = application_directory.join(OPENBLAS_DLL_NAME);
        if !runtime.is_file() {
            return Err(MarianError::MissingRuntime(runtime));
        }
        if !runtime_dependency.is_file() {
            return Err(MarianError::MissingRuntimeDependency(runtime_dependency));
        }
        Ok(Self::new(
            runtime,
            model_dir,
            startup_timeout,
            batch_timeout,
        ))
    }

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
        let runtime_dependency = self
            .runtime
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(OPENBLAS_DLL_NAME);
        if !runtime_dependency.is_file() {
            issues.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                message: format!("Marian 运行时依赖不存在：{}", runtime_dependency.display()),
            });
        }
        if self.model_dir.is_dir() {
            if let Err(error) = model_file(&self.model_dir) {
                issues.push(ValidationIssue {
                    severity: ValidationSeverity::Error,
                    message: error.to_string(),
                });
            }
            if let Err(error) = vocabulary_file(&self.model_dir) {
                issues.push(ValidationIssue {
                    severity: ValidationSeverity::Error,
                    message: error.to_string(),
                });
            }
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
            return Err(MarianError::Validation(
                validation
                    .issues
                    .iter()
                    .filter(|issue| issue.severity == ValidationSeverity::Error)
                    .map(|issue| issue.message.as_str())
                    .collect::<Vec<_>>()
                    .join("；"),
            ));
        }
        let model_file = model_file(&self.model_dir)?;
        let vocabulary = vocabulary_file(&self.model_dir)?;
        let temporary_directory = temporary_input_directory()?;
        let source_file = temporary_directory.join("source.txt");
        let hypothesis_file = temporary_directory.join("hypothesis.txt");
        write_input_file(
            &source_file,
            samples.iter().map(|sample| sample.source.as_str()),
        )?;
        write_input_file(
            &hypothesis_file,
            samples.iter().map(|sample| sample.hypothesis.as_str()),
        )?;
        let mut child = Command::new(&self.runtime)
            .arg("evaluate")
            .arg("--model")
            .arg(&model_file)
            .arg("--vocabs")
            .arg(&vocabulary)
            .arg(&vocabulary)
            .arg("--input-types")
            .arg("sequence")
            .arg("sequence")
            .arg("--train-sets")
            .arg(&source_file)
            .arg(&hypothesis_file)
            .arg("--output")
            .arg("stdout")
            .arg("--cpu-threads")
            .arg("1")
            .arg("--mini-batch")
            .arg("1")
            .arg("--maxi-batch")
            .arg("1")
            .arg("--average")
            .arg("skip")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .current_dir(self.runtime.parent().unwrap_or_else(|| Path::new(".")))
            .spawn()
            .map_err(|error| {
                let _ = fs::remove_dir_all(&temporary_directory);
                MarianError::Spawn(error.to_string())
            })?;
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
                    let _ = fs::remove_dir_all(&temporary_directory);
                    return Err(MarianError::RuntimeExit(
                        status.code(),
                        error_lines.join("\n"),
                    ));
                }
                let result = parse_scores(samples, &lines);
                let _ = fs::remove_dir_all(&temporary_directory);
                return result;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_dir_all(&temporary_directory);
                return Err(MarianError::Timeout {
                    timeout_ms: self.startup_timeout.max(self.batch_timeout).as_millis() as u64,
                });
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn model_file(model_dir: &Path) -> Result<PathBuf, MarianError> {
    let mut candidates = fs::read_dir(model_dir)
        .map_err(MarianError::ModelRead)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && matches!(
                    path.extension().and_then(|extension| extension.to_str()),
                    Some("bin") | Some("npz")
                )
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|path| {
        if path.extension().and_then(|extension| extension.to_str()) == Some("bin") {
            0
        } else {
            1
        }
    });
    candidates
        .into_iter()
        .next()
        .ok_or_else(|| MarianError::MissingModelFile(model_dir.join("*.bin 或 *.npz")))
}

fn vocabulary_file(model_dir: &Path) -> Result<PathBuf, MarianError> {
    let vocabulary = model_dir.join("vocab.spm");
    if vocabulary.is_file() {
        Ok(vocabulary)
    } else {
        Err(MarianError::MissingVocabulary(vocabulary))
    }
}

fn temporary_input_directory() -> Result<PathBuf, MarianError> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let directory = std::env::temp_dir().join(format!(
        "asrmtbench-cometkiwi-{}-{nonce}",
        std::process::id(),
    ));
    fs::create_dir_all(&directory).map_err(MarianError::ModelRead)?;
    Ok(directory)
}

fn write_input_file<'a>(
    path: &Path,
    lines: impl Iterator<Item = &'a str>,
) -> Result<(), MarianError> {
    let mut file = File::create(path).map_err(MarianError::ModelRead)?;
    for line in lines {
        let line = line
            .replace('\r', " ")
            .replace('\n', " ")
            .replace('\t', " ");
        writeln!(file, "{line}").map_err(MarianError::ModelRead)?;
    }
    Ok(())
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
        let score = line
            .split_whitespace()
            .next()
            .ok_or_else(|| MarianError::Protocol("Marian 输出了空行".to_owned()))?
            .parse::<f64>()
            .map_err(|error| MarianError::Protocol(error.to_string()))?;
        if !(0.0..=1.0).contains(&score) || !score.is_finite() {
            return Err(MarianError::ScoreOutOfRange { score });
        }
        scores.push(SemanticScore {
            id: sample.id.clone(),
            score,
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
        let error = parse_scores(&samples, &["1.2".to_owned()]).expect_err("越界分数应失败");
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
        let error =
            parse_scores(&sample_batch(), &["0.5".to_owned()]).expect_err("输出条数不一致应失败");
        assert!(matches!(error, MarianError::Protocol(message) if message.contains("输出条数")));
    }

    #[test]
    fn scorer_输出分数时可以解析() {
        let lines = vec!["0.5".to_owned(), "0.75".to_owned()];
        let scores = parse_scores(&sample_batch(), &lines).expect("Marian 分数应能解析");
        assert_eq!(scores[0].score, 0.5);
        assert_eq!(scores[1].score, 0.75);
    }

    #[test]
    fn 非数值分数时失败() {
        let samples = vec![SemanticSample {
            id: "1".to_owned(),
            source: "a".to_owned(),
            hypothesis: "b".to_owned(),
        }];
        let error = parse_scores(&samples, &["bad".to_owned()]).expect_err("非数值分数应失败");
        assert!(matches!(error, MarianError::Protocol(_)));
    }
}
