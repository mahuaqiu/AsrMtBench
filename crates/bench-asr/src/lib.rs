use bench_core::{
    AlignmentCell, AlignmentOperation, AsrEvaluationConfig, AsrLanguage, AsrSample,
    AsrSampleResult, EntityCount, EntityMetrics, EvaluationSummary,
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
    entities: Option<&[String]>,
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

    if let Some(list) = entities {
        if !list.is_empty() {
            let mut ref_all = String::new();
            let mut hyp_all = String::new();
            for sample in samples {
                let nr = normalize_text(&sample.reference, &config.normalization);
                let nh = normalize_text(&sample.hypothesis, &config.normalization);
                if !ref_all.is_empty() {
                    ref_all.push('\n');
                    hyp_all.push('\n');
                }
                ref_all.push_str(&nr);
                hyp_all.push_str(&nh);
            }
            summary.entity = Some(compute_entity_metrics(
                &ref_all,
                &hyp_all,
                list,
                config.language,
            ));
        }
    }

    Ok((results, summary))
}

fn count_entity_occurrences(text: &str, entity: &str, language: AsrLanguage) -> usize {
    if entity.is_empty() {
        return 0;
    }
    match language {
        AsrLanguage::English => text
            .split_whitespace()
            .filter(|token| *token == entity)
            .count(),
        AsrLanguage::Chinese => {
            // 不重叠子串计数
            let mut count = 0;
            let mut start = 0;
            while let Some(pos) = text[start..].find(entity) {
                count += 1;
                start += pos + entity.len();
            }
            count
        }
    }
}

fn compute_entity_metrics(
    reference_corpus: &str,
    hypothesis_corpus: &str,
    entities: &[String],
    language: AsrLanguage,
) -> EntityMetrics {
    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut fn_ = 0usize;
    let mut per_entity = Vec::new();
    for entity in entities {
        let key = match language {
            AsrLanguage::English => entity.to_lowercase(),
            AsrLanguage::Chinese => entity.clone(),
        };
        let rc = count_entity_occurrences(reference_corpus, &key, language);
        let hc = count_entity_occurrences(hypothesis_corpus, &key, language);
        if rc == 0 && hc == 0 {
            continue;
        }
        let t = rc.min(hc);
        let f_n = rc.saturating_sub(hc);
        let f_p = hc.saturating_sub(rc);
        tp += t;
        fn_ += f_n;
        fp += f_p;
        per_entity.push(EntityCount {
            entity: entity.clone(),
            reference_count: rc,
            hypothesis_count: hc,
            tp: t,
            fp: f_p,
            fn_: f_n,
        });
    }
    let precision = if tp + fp > 0 {
        Some(tp as f64 / (tp + fp) as f64)
    } else {
        None
    };
    let recall = if tp + fn_ > 0 {
        Some(tp as f64 / (tp + fn_) as f64)
    } else {
        None
    };
    let f1 = match (precision, recall) {
        (Some(p), Some(r)) if p + r > 0.0 => Some(2.0 * p * r / (p + r)),
        _ => None,
    };
    EntityMetrics {
        precision,
        recall,
        f1,
        tp,
        fp,
        fn_,
        per_entity,
    }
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
    use bench_core::{AsrEvaluationConfig, AsrLanguage, AsrSample, AsrUnit, NormalizationConfig};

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
        let (_, summary) = evaluate_samples(&samples, &config(AsrUnit::Character), None).unwrap();
        assert_eq!(summary.error_sentences, 0);
        assert_eq!(summary.sentence_error_rate, Some(0.0));
    }

    #[test]
    fn ser_按句错误率大于零计错() {
        let samples = vec![
            sample("今天去上海开会", "今天去上海开会"),
            sample("我爱代码", "我爱写代码"), // 有插入
        ];
        let (_, summary) = evaluate_samples(&samples, &config(AsrUnit::Character), None).unwrap();
        assert_eq!(summary.total_samples, 2);
        assert_eq!(summary.error_sentences, 1);
        assert_eq!(summary.sentence_error_rate, Some(0.5));
    }

    #[test]
    fn ser_空参考且识别非空计为错误句() {
        let samples = vec![sample("", "有内容")];
        let (results, summary) =
            evaluate_samples(&samples, &config(AsrUnit::Character), None).unwrap();
        assert_eq!(results[0].error_rate, None);
        assert_eq!(summary.error_sentences, 1);
        assert_eq!(summary.sentence_error_rate, Some(1.0));
    }

    #[test]
    fn entity_prf_规格样例() {
        // 标准：我从北京飞往上海见华为的客户 / 北京天气很好 / 今天去上海开会
        // 识别：我从北京飞往上海见华未的客户 / 南京天气很好 / 今天去上海开会
        // 实体：北京 上海 华为 → TP=3 FN=2 FP=0 → P=1 R=0.6 F1=0.75
        let samples = vec![
            sample(
                "我从北京飞往上海见华为的客户",
                "我从北京飞往上海见华未的客户",
            ),
            sample("北京天气很好", "南京天气很好"),
            sample("今天去上海开会", "今天去上海开会"),
        ];
        let entities = vec!["北京".into(), "上海".into(), "华为".into()];
        let mut cfg = config(AsrUnit::Character);
        cfg.language = AsrLanguage::Chinese;
        cfg.normalization = AsrLanguage::Chinese.default_normalization();
        let (_, summary) = evaluate_samples(&samples, &cfg, Some(&entities)).unwrap();
        let entity = summary.entity.expect("应有 entity");
        assert_eq!(entity.tp, 3);
        assert_eq!(entity.fn_, 2);
        assert_eq!(entity.fp, 0);
        assert!((entity.precision.unwrap() - 1.0).abs() < 1e-9);
        assert!((entity.recall.unwrap() - 0.6).abs() < 1e-9);
        assert!((entity.f1.unwrap() - 0.75).abs() < 1e-9);
    }

    #[test]
    fn entity_无词表为_none() {
        let samples = vec![sample("北京", "北京")];
        let (_, summary) = evaluate_samples(&samples, &config(AsrUnit::Character), None).unwrap();
        assert!(summary.entity.is_none());
    }

    #[test]
    fn entity_英文整词不匹配子串() {
        // 两侧仅有 Yorkshire，无整词 York；词表 "York" 不得按子串命中
        let samples = vec![sample("I love New Yorkshire city", "I love New Yorkshire")];
        let entities = vec!["York".into()];
        let mut cfg = config(AsrUnit::Word);
        cfg.language = AsrLanguage::English;
        cfg.normalization = AsrLanguage::English.default_normalization();
        let (_, summary) = evaluate_samples(&samples, &cfg, Some(&entities)).unwrap();
        let entity = summary.entity.unwrap();
        // 正规化小写后，reference/hypothesis 均无整词 york → 跳过计数
        assert_eq!(entity.tp + entity.fn_ + entity.fp, 0);
    }
}
