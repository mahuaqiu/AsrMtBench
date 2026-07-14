use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

use bench_core::{AsrSample, MtSample};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum InputError {
    #[error("无法打开输入文件 {path}: {source}")]
    Open {
        path: String,
        source: std::io::Error,
    },
    #[error("读取输入文件 {path} 失败: {source}")]
    Read {
        path: String,
        source: std::io::Error,
    },
    #[error("CSV 文件 {path} 缺少必需列：{column}")]
    MissingColumn { path: String, column: String },
    #[error("CSV 文件 {path} 第 {row} 行解析失败：{message}")]
    CsvRow {
        path: String,
        row: usize,
        message: String,
    },
    #[error("JSONL 文件 {path} 第 {row} 行解析失败：{message}")]
    JsonlRow {
        path: String,
        row: usize,
        message: String,
    },
    #[error("JSONL 文件 {path} 第 {row} 行缺少字段：{column}")]
    MissingJsonField {
        path: String,
        row: usize,
        column: String,
    },
    #[error("TXT 文件行数不一致：标准文本 {reference_lines} 行，识别文本 {hypothesis_lines} 行")]
    LineCountMismatch {
        reference_lines: usize,
        hypothesis_lines: usize,
    },
}

pub fn read_mt_csv(path: &Path) -> Result<Vec<MtSample>, InputError> {
    let path_text = path.display().to_string();
    let file = File::open(path).map_err(|source| InputError::Open {
        path: path_text.clone(),
        source,
    })?;
    let mut reader = csv::Reader::from_reader(file);
    let headers = reader
        .headers()
        .map_err(|error| InputError::CsvRow {
            path: path_text.clone(),
            row: 1,
            message: error.to_string(),
        })?
        .clone();
    let id_index = headers.iter().position(|header| header == "id");
    let source_index = headers.iter().position(|header| header == "source");
    let hypothesis_index = required_column(&headers, "hypothesis", &path_text)?;
    let reference_indices = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == "reference" || header.starts_with("reference_"))
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    if reference_indices.is_empty() {
        return Err(InputError::MissingColumn {
            path: path_text,
            column: "reference 或 references".to_owned(),
        });
    }

    let mut samples = Vec::new();
    for (record_index, record_result) in reader.records().enumerate() {
        let row = record_index + 2;
        let record = record_result.map_err(|error| InputError::CsvRow {
            path: path.display().to_string(),
            row,
            message: error.to_string(),
        })?;
        let id = id_index
            .and_then(|index| record.get(index))
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| record_index.to_string());
        let references = reference_indices
            .iter()
            .filter_map(|index| record.get(*index))
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .collect();
        let mut metadata = BTreeMap::new();
        for (index, header) in headers.iter().enumerate() {
            if index != hypothesis_index
                && Some(index) != id_index
                && Some(index) != source_index
                && !reference_indices.contains(&index)
            {
                if let Some(value) = record.get(index) {
                    metadata.insert(header.to_owned(), value.to_owned());
                }
            }
        }
        samples.push(MtSample {
            id,
            source: source_index
                .and_then(|index| record.get(index))
                .map(str::to_owned),
            references,
            hypothesis: record.get(hypothesis_index).unwrap_or_default().to_owned(),
            metadata,
        });
    }
    Ok(samples)
}

pub fn read_mt_jsonl(path: &Path) -> Result<Vec<MtSample>, InputError> {
    let path_text = path.display().to_string();
    let file = File::open(path).map_err(|source| InputError::Open {
        path: path_text.clone(),
        source,
    })?;
    let reader = BufReader::new(file);
    let mut samples = Vec::new();
    for (line_index, line_result) in reader.lines().enumerate() {
        let row = line_index + 1;
        let line = line_result.map_err(|source| InputError::Read {
            path: path_text.clone(),
            source,
        })?;
        if line.trim().is_empty() {
            continue;
        }
        let value: serde_json::Value =
            serde_json::from_str(&line).map_err(|error| InputError::JsonlRow {
                path: path_text.clone(),
                row,
                message: error.to_string(),
            })?;
        let object = value.as_object().ok_or_else(|| InputError::JsonlRow {
            path: path_text.clone(),
            row,
            message: "每行必须是 JSON 对象".to_owned(),
        })?;
        let id = string_field(object, "id").unwrap_or_else(|| samples.len().to_string());
        let hypothesis = required_json_string(object, "hypothesis", &path_text, row)?;
        let references =
            if let Some(values) = object.get("references").and_then(|value| value.as_array()) {
                values
                    .iter()
                    .filter_map(|value| value.as_str().map(str::to_owned))
                    .collect()
            } else if let Some(reference) = string_field(object, "reference") {
                vec![reference]
            } else {
                return Err(InputError::MissingJsonField {
                    path: path_text,
                    row,
                    column: "reference 或 references".to_owned(),
                });
            };
        let source = string_field(object, "source");
        let mut metadata = BTreeMap::new();
        for (key, value) in object {
            if key != "id"
                && key != "source"
                && key != "reference"
                && key != "references"
                && key != "hypothesis"
            {
                metadata.insert(key.clone(), value_to_text(value));
            }
        }
        samples.push(MtSample {
            id,
            source,
            references,
            hypothesis,
            metadata,
        });
    }
    Ok(samples)
}
pub fn read_asr_csv(path: &Path) -> Result<Vec<AsrSample>, InputError> {
    let path_text = path.display().to_string();
    let file = File::open(path).map_err(|source| InputError::Open {
        path: path_text.clone(),
        source,
    })?;
    let mut reader = csv::Reader::from_reader(file);
    let headers = reader
        .headers()
        .map_err(|error| InputError::CsvRow {
            path: path_text.clone(),
            row: 1,
            message: error.to_string(),
        })?
        .clone();
    let id_index = headers.iter().position(|header| header == "id");
    let reference_index = required_column(&headers, "reference", &path_text)?;
    let hypothesis_index = required_column(&headers, "hypothesis", &path_text)?;

    let mut samples = Vec::new();
    for (record_index, record_result) in reader.records().enumerate() {
        let row = record_index + 2;
        let record = record_result.map_err(|error| InputError::CsvRow {
            path: path_text.clone(),
            row,
            message: error.to_string(),
        })?;
        let id = id_index
            .and_then(|index| record.get(index))
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| record_index.to_string());
        let mut metadata = BTreeMap::new();
        for (index, header) in headers.iter().enumerate() {
            if index != reference_index && index != hypothesis_index && Some(index) != id_index {
                if let Some(value) = record.get(index) {
                    metadata.insert(header.to_owned(), value.to_owned());
                }
            }
        }
        samples.push(AsrSample {
            id,
            reference: record.get(reference_index).unwrap_or_default().to_owned(),
            hypothesis: record.get(hypothesis_index).unwrap_or_default().to_owned(),
            metadata,
        });
    }
    Ok(samples)
}

pub fn read_asr_jsonl(path: &Path) -> Result<Vec<AsrSample>, InputError> {
    let path_text = path.display().to_string();
    let file = File::open(path).map_err(|source| InputError::Open {
        path: path_text.clone(),
        source,
    })?;
    let reader = BufReader::new(file);
    let mut samples = Vec::new();
    for (line_index, line_result) in reader.lines().enumerate() {
        let row = line_index + 1;
        let line = line_result.map_err(|source| InputError::Read {
            path: path_text.clone(),
            source,
        })?;
        if line.trim().is_empty() {
            continue;
        }
        let value: serde_json::Value =
            serde_json::from_str(&line).map_err(|error| InputError::JsonlRow {
                path: path_text.clone(),
                row,
                message: error.to_string(),
            })?;
        let object = value.as_object().ok_or_else(|| InputError::JsonlRow {
            path: path_text.clone(),
            row,
            message: "每行必须是 JSON 对象".to_owned(),
        })?;
        let id = string_field(object, "id").unwrap_or_else(|| samples.len().to_string());
        let reference = required_json_string(object, "reference", &path_text, row)?;
        let hypothesis = required_json_string(object, "hypothesis", &path_text, row)?;
        let mut metadata = BTreeMap::new();
        for (key, value) in object {
            if key != "id" && key != "reference" && key != "hypothesis" {
                metadata.insert(key.clone(), value_to_text(value));
            }
        }
        samples.push(AsrSample {
            id,
            reference,
            hypothesis,
            metadata,
        });
    }
    Ok(samples)
}

pub fn read_asr_txt_pair(
    reference_path: &Path,
    hypothesis_path: &Path,
) -> Result<Vec<AsrSample>, InputError> {
    let reference_lines = read_lines(reference_path)?;
    let hypothesis_lines = read_lines(hypothesis_path)?;
    if reference_lines.len() != hypothesis_lines.len() {
        return Err(InputError::LineCountMismatch {
            reference_lines: reference_lines.len(),
            hypothesis_lines: hypothesis_lines.len(),
        });
    }
    Ok(reference_lines
        .into_iter()
        .zip(hypothesis_lines)
        .enumerate()
        .map(|(index, (reference, hypothesis))| AsrSample {
            id: index.to_string(),
            reference,
            hypothesis,
            metadata: BTreeMap::new(),
        })
        .collect())
}

fn read_lines(path: &Path) -> Result<Vec<String>, InputError> {
    let path_text = path.display().to_string();
    let file = File::open(path).map_err(|source| InputError::Open {
        path: path_text.clone(),
        source,
    })?;
    BufReader::new(file)
        .lines()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|source| InputError::Read {
            path: path_text,
            source,
        })
}

fn required_column(
    headers: &csv::StringRecord,
    column: &str,
    path: &str,
) -> Result<usize, InputError> {
    headers
        .iter()
        .position(|header| header == column)
        .ok_or_else(|| InputError::MissingColumn {
            path: path.to_owned(),
            column: column.to_owned(),
        })
}

fn string_field(object: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<String> {
    object
        .get(key)
        .and_then(|value| value.as_str())
        .map(str::to_owned)
}

fn required_json_string(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    path: &str,
    row: usize,
) -> Result<String, InputError> {
    string_field(object, key).ok_or_else(|| InputError::MissingJsonField {
        path: path.to_owned(),
        row,
        column: key.to_owned(),
    })
}

fn value_to_text(value: &serde_json::Value) -> String {
    value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temporary_path(extension: &str) -> std::path::PathBuf {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("系统时间应有效")
            .as_nanos();
        std::env::temp_dir().join(format!("asrmtbench-io-{suffix}.{extension}"))
    }

    #[test]
    fn 可以读取_csv_并保留额外字段() {
        let path = temporary_path("csv");
        std::fs::write(
            &path,
            "id,reference,hypothesis,source\n1,我爱你,我爱他,extra\n",
        )
        .expect("应能写入测试文件");
        let samples = read_asr_csv(&path).expect("CSV 应能读取");
        assert_eq!(samples[0].id, "1");
        assert_eq!(samples[0].metadata["source"], "extra");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn 可以读取_jsonl() {
        let path = temporary_path("jsonl");
        std::fs::write(
            &path,
            "{\"reference\":\"我\",\"hypothesis\":\"你\",\"score\":1}\n",
        )
        .expect("应能写入测试文件");
        let samples = read_asr_jsonl(&path).expect("JSONL 应能读取");
        assert_eq!(samples[0].id, "0");
        assert_eq!(samples[0].metadata["score"], "1");
        let _ = std::fs::remove_file(path);
    }
}
