use bench_core::{
    AlignmentCell, AlignmentOperation, AsrEvaluationConfig, AsrSample, AsrSampleResult,
    EvaluationSummary,
};
use bench_text::{normalize_text, tokenize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AsrError {
    #[error("编辑距离矩阵过大：{cells} 个单元格超过上限 {max_cells}")]
    MatrixTooLarge { cells: usize, max_cells: usize },
}

#[derive(Debug, Clone, Copy, Default)]
struct Counts {
    correct: usize,
    substitutions: usize,
    deletions: usize,
    insertions: usize,
}

impl Counts {
    fn error_count(self) -> usize {
        self.substitutions + self.deletions + self.insertions
    }
}

pub fn evaluate_sample(
    sample: &AsrSample,
    config: &AsrEvaluationConfig,
) -> Result<AsrSampleResult, AsrError> {
    let normalized_reference = normalize_text(&sample.reference, &config.normalization);
    let normalized_hypothesis = normalize_text(&sample.hypothesis, &config.normalization);
    let reference_units = tokenize(&normalized_reference, &config.unit);
    let hypothesis_units = tokenize(&normalized_hypothesis, &config.unit);
    let alignment = align(
        &reference_units,
        &hypothesis_units,
        config.alignment.max_cells,
    )?;

    let counts = count_operations(&alignment);
    let error_rate = if reference_units.is_empty() {
        None
    } else {
        Some(counts.error_count() as f64 / reference_units.len() as f64)
    };

    Ok(AsrSampleResult {
        id: sample.id.clone(),
        reference: sample.reference.clone(),
        hypothesis: sample.hypothesis.clone(),
        normalized_reference,
        normalized_hypothesis,
        reference_units: reference_units.len(),
        hypothesis_units: hypothesis_units.len(),
        correct: counts.correct,
        substitutions: counts.substitutions,
        deletions: counts.deletions,
        insertions: counts.insertions,
        error_rate,
        alignment,
        metadata: sample.metadata.clone(),
    })
}

pub fn evaluate_samples(
    samples: &[AsrSample],
    config: &AsrEvaluationConfig,
) -> Result<(Vec<AsrSampleResult>, EvaluationSummary), AsrError> {
    let mut results = Vec::with_capacity(samples.len());
    let mut summary = EvaluationSummary {
        total_samples: samples.len(),
        valid_samples: 0,
        total_reference_units: 0,
        total_hypothesis_units: 0,
        correct: 0,
        substitutions: 0,
        deletions: 0,
        insertions: 0,
        error_rate: None,
        error_sentences: 0,
        sentence_error_rate: None,
        entity: None,
    };

    for sample in samples {
        let result = evaluate_sample(sample, config)?;
        summary.valid_samples += 1;
        summary.total_reference_units += result.reference_units;
        summary.total_hypothesis_units += result.hypothesis_units;
        summary.correct += result.correct;
        summary.substitutions += result.substitutions;
        summary.deletions += result.deletions;
        summary.insertions += result.insertions;

        let is_error_sentence = match result.error_rate {
            Some(rate) => rate > 0.0,
            None => true, // 空参考等
        };
        if is_error_sentence {
            summary.error_sentences += 1;
        }

        results.push(result);
    }

    if summary.total_reference_units > 0 {
        summary.error_rate = Some(
            (summary.substitutions + summary.deletions + summary.insertions) as f64
                / summary.total_reference_units as f64,
        );
    }

    if summary.total_samples > 0 {
        summary.sentence_error_rate =
            Some(summary.error_sentences as f64 / summary.total_samples as f64);
    }

    Ok((results, summary))
}

fn align(
    reference: &[String],
    hypothesis: &[String],
    max_cells: usize,
) -> Result<Vec<AlignmentCell>, AsrError> {
    let rows = reference.len() + 1;
    let columns = hypothesis.len() + 1;
    let cells = rows.checked_mul(columns).ok_or(AsrError::MatrixTooLarge {
        cells: usize::MAX,
        max_cells,
    })?;
    if cells > max_cells {
        return Err(AsrError::MatrixTooLarge { cells, max_cells });
    }

    let mut distances = vec![vec![0usize; columns]; rows];
    for row in 1..rows {
        distances[row][0] = row;
    }
    for column in 1..columns {
        distances[0][column] = column;
    }

    for row in 1..rows {
        for column in 1..columns {
            let substitution_cost = usize::from(reference[row - 1] != hypothesis[column - 1]);
            let substitution = distances[row - 1][column - 1] + substitution_cost;
            let deletion = distances[row - 1][column] + 1;
            let insertion = distances[row][column - 1] + 1;
            distances[row][column] = substitution.min(deletion).min(insertion);
        }
    }

    let mut operations = Vec::with_capacity(reference.len() + hypothesis.len());
    let mut row = reference.len();
    let mut column = hypothesis.len();

    while row > 0 || column > 0 {
        if row > 0
            && column > 0
            && reference[row - 1] == hypothesis[column - 1]
            && distances[row][column] == distances[row - 1][column - 1]
        {
            operations.push(AlignmentCell {
                operation: AlignmentOperation::Correct {
                    reference: reference[row - 1].clone(),
                    hypothesis: hypothesis[column - 1].clone(),
                },
            });
            row -= 1;
            column -= 1;
            continue;
        }

        if row > 0 && column > 0 && distances[row][column] == distances[row - 1][column - 1] + 1 {
            operations.push(AlignmentCell {
                operation: AlignmentOperation::Substitute {
                    reference: reference[row - 1].clone(),
                    hypothesis: hypothesis[column - 1].clone(),
                },
            });
            row -= 1;
            column -= 1;
            continue;
        }

        if row > 0 && distances[row][column] == distances[row - 1][column] + 1 {
            operations.push(AlignmentCell {
                operation: AlignmentOperation::Delete {
                    reference: reference[row - 1].clone(),
                },
            });
            row -= 1;
            continue;
        }

        if column > 0 && distances[row][column] == distances[row][column - 1] + 1 {
            operations.push(AlignmentCell {
                operation: AlignmentOperation::Insert {
                    hypothesis: hypothesis[column - 1].clone(),
                },
            });
            column -= 1;
            continue;
        }

        unreachable!("编辑距离矩阵与回溯状态不一致");
    }

    operations.reverse();
    Ok(operations)
}

fn count_operations(alignment: &[AlignmentCell]) -> Counts {
    alignment
        .iter()
        .fold(Counts::default(), |mut counts, cell| {
            match cell.operation {
                AlignmentOperation::Correct { .. } => counts.correct += 1,
                AlignmentOperation::Substitute { .. } => counts.substitutions += 1,
                AlignmentOperation::Delete { .. } => counts.deletions += 1,
                AlignmentOperation::Insert { .. } => counts.insertions += 1,
            }
            counts
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_core::{AsrEvaluationConfig, AsrSample, AsrUnit, NormalizationConfig};

    fn sample(reference: &str, hypothesis: &str) -> AsrSample {
        AsrSample {
            id: "test".to_owned(),
            reference: reference.to_owned(),
            hypothesis: hypothesis.to_owned(),
            metadata: Default::default(),
        }
    }

    fn config(unit: AsrUnit) -> AsrEvaluationConfig {
        AsrEvaluationConfig {
            unit,
            normalization: NormalizationConfig::default(),
            ..AsrEvaluationConfig::default()
        }
    }

    #[test]
    fn 中文_cer_以字符为分母() {
        let result = evaluate_sample(
            &sample("我爱代码", "我爱写代码"),
            &config(AsrUnit::Character),
        )
        .expect("评测应成功");
        assert_eq!(result.reference_units, 4);
        assert_eq!(result.insertions, 1);
        assert_eq!(result.error_rate, Some(0.25));
    }

    #[test]
    fn 英文_wer_以单词为分母() {
        let result = evaluate_sample(
            &sample("I love Rust", "I like Rust"),
            &config(AsrUnit::Word),
        )
        .expect("评测应成功");
        assert_eq!(result.reference_units, 3);
        assert_eq!(result.substitutions, 1);
        assert!((result.error_rate.expect("应有错误率") - 1.0 / 3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn 回溯优先选择替换再选择删除和插入() {
        let result =
            evaluate_sample(&sample("ab", "c"), &config(AsrUnit::Character)).expect("评测应成功");
        assert_eq!(result.substitutions, 1);
        assert_eq!(result.deletions, 1);
        assert_eq!(result.insertions, 0);
    }

    #[test]
    fn 允许错误率超过百分之百() {
        let result = evaluate_sample(&sample("a", "abcdef"), &config(AsrUnit::Character))
            .expect("评测应成功");
        assert!(result.error_rate.expect("应有错误率") > 1.0);
    }

    #[test]
    fn 超过矩阵上限时返回错误() {
        let config = AsrEvaluationConfig {
            alignment: bench_core::AlignmentConfig { max_cells: 1 },
            ..config(AsrUnit::Character)
        };
        let error = evaluate_sample(&sample("abc", "abc"), &config).expect_err("应超过上限");
        assert!(matches!(error, AsrError::MatrixTooLarge { .. }));
    }

    #[test]
    fn ser_全对为零() {
        let samples = vec![
            sample("今天去上海开会", "今天去上海开会"),
            sample("明天讨论方案", "明天讨论方案"),
        ];
        let (_, summary) = evaluate_samples(&samples, &config(AsrUnit::Character)).unwrap();
        assert_eq!(summary.error_sentences, 0);
        assert_eq!(summary.sentence_error_rate, Some(0.0));
    }

    #[test]
    fn ser_按句错误率大于零计错() {
        let samples = vec![
            sample("今天去上海开会", "今天去上海开会"),
            sample("我爱代码", "我爱写代码"), // 有插入
        ];
        let (_, summary) = evaluate_samples(&samples, &config(AsrUnit::Character)).unwrap();
        assert_eq!(summary.total_samples, 2);
        assert_eq!(summary.error_sentences, 1);
        assert_eq!(summary.sentence_error_rate, Some(0.5));
    }

    #[test]
    fn ser_空参考且识别非空计为错误句() {
        let samples = vec![sample("", "有内容")];
        let (results, summary) = evaluate_samples(&samples, &config(AsrUnit::Character)).unwrap();
        assert_eq!(results[0].error_rate, None);
        assert_eq!(summary.error_sentences, 1);
        assert_eq!(summary.sentence_error_rate, Some(1.0));
    }
}
