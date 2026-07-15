use std::{
    collections::{BTreeMap, HashSet},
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
    #[error("TXT 文件行数不一致：一侧 {reference_lines} 行，另一侧 {hypothesis_lines} 行")]
    LineCountMismatch {
        reference_lines: usize,
        hypothesis_lines: usize,
    },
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
            id: (index + 1).to_string(),
            reference,
            hypothesis,
            metadata: BTreeMap::new(),
        })
        .collect())
}

pub fn read_entity_lexicon(path: &Path) -> Result<Vec<String>, InputError> {
    let lines = read_lines(path)?;
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for line in lines {
        let item = line.trim();
        if item.is_empty() {
            continue;
        }
        if seen.insert(item.to_owned()) {
            out.push(item.to_owned());
        }
    }
    Ok(out)
}

pub fn read_mt_txt_set(
    source: Option<&Path>,
    reference: Option<&Path>,
    hypothesis: &Path,
) -> Result<Vec<MtSample>, InputError> {
    let hyp = read_lines(hypothesis)?;
    let src = match source {
        Some(p) => Some(read_lines(p)?),
        None => None,
    };
    let refs = match reference {
        Some(p) => Some(read_lines(p)?),
        None => None,
    };
    if let Some(s) = &src {
        if s.len() != hyp.len() {
            return Err(InputError::LineCountMismatch {
                reference_lines: s.len(),
                hypothesis_lines: hyp.len(),
            });
        }
    }
    if let Some(r) = &refs {
        if r.len() != hyp.len() {
            return Err(InputError::LineCountMismatch {
                reference_lines: r.len(),
                hypothesis_lines: hyp.len(),
            });
        }
    }
    Ok(hyp
        .into_iter()
        .enumerate()
        .map(|(index, hypothesis)| MtSample {
            id: (index + 1).to_string(),
            source: src.as_ref().map(|lines| lines[index].clone()),
            references: refs
                .as_ref()
                .map(|lines| vec![lines[index].clone()])
                .unwrap_or_default(),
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
    fn 实体词典去重保序() {
        let path = temporary_path("txt");
        std::fs::write(&path, "北京\n上海\n北京\n\n华为\n").unwrap();
        let entities = read_entity_lexicon(&path).unwrap();
        assert_eq!(entities, vec!["北京", "上海", "华为"]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn mt_txt_行数不一致报错() {
        let r = temporary_path("ref.txt");
        let h = temporary_path("hyp.txt");
        std::fs::write(&r, "a\nb\n").unwrap();
        std::fs::write(&h, "a\n").unwrap();
        let err = read_mt_txt_set(None, Some(&r), &h).unwrap_err();
        assert!(matches!(err, InputError::LineCountMismatch { .. }));
        let _ = std::fs::remove_file(r);
        let _ = std::fs::remove_file(h);
    }

    #[test]
    fn asr_txt_id_从1开始() {
        let r = temporary_path("ref.txt");
        let h = temporary_path("hyp.txt");
        std::fs::write(&r, "甲\n乙\n").unwrap();
        std::fs::write(&h, "甲\n乙\n").unwrap();
        let samples = read_asr_txt_pair(&r, &h).unwrap();
        assert_eq!(samples[0].id, "1");
        assert_eq!(samples[1].id, "2");
        let _ = std::fs::remove_file(r);
        let _ = std::fs::remove_file(h);
    }
}
