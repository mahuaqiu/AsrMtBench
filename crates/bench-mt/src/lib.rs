use std::collections::HashMap;

use bench_marian::SemanticMetricProvider;

use bench_core::{
    BleuConfig, BleuSmoothing, BleuTokenizer, ChrfConfig, MtEvaluationConfig, MtEvaluationSummary,
    MtSample, MtSampleResult, SemanticSample,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MtError {
    #[error("MT 样本 {sample_id} 缺少标准译文")]
    MissingReference { sample_id: String },
    #[error("BLEU 阶数必须在 1 到 4 之间")]
    InvalidBleuOrder,
    #[error("chrF 字符阶数必须大于 0")]
    InvalidChrfOrder,
    #[error("chrF beta 必须大于 0")]
    InvalidChrfBeta,
    #[error("COMETKiwi 验证失败：{0}")]
    CometKiwiValidation(String),
    #[error("MT 样本 {sample_id} 缺少 source，无法运行 COMETKiwi")]
    MissingSource { sample_id: String },
}

pub fn evaluate_samples(
    samples: &[MtSample],
    config: &MtEvaluationConfig,
) -> Result<(Vec<MtSampleResult>, MtEvaluationSummary), MtError> {
    validate_config(config)?;
    let cometkiwi_scores = if let Some(comet_config) = &config.cometkiwi {
        if !comet_config.license_acknowledged {
            return Err(MtError::CometKiwiValidation(
                "模型验证未通过或尚未确认 CC BY-NC-SA 4.0 许可".to_owned(),
            ));
        }
        let provider = bench_marian::MarianProvider::from_application_directory(
            std::time::Duration::from_millis(comet_config.startup_timeout_ms),
            std::time::Duration::from_millis(comet_config.batch_timeout_ms),
        )
        .map_err(|error| MtError::CometKiwiValidation(error.to_string()))?;
        let validation = provider
            .validate()
            .map_err(|error| MtError::CometKiwiValidation(error.to_string()))?;
        if !validation.valid {
            return Err(MtError::CometKiwiValidation(
                validation
                    .issues
                    .iter()
                    .map(|issue| issue.message.as_str())
                    .collect::<Vec<_>>()
                    .join("；"),
            ));
        }
        let semantic_samples = samples
            .iter()
            .map(|sample| {
                let source = sample
                    .source
                    .clone()
                    .ok_or_else(|| MtError::MissingSource {
                        sample_id: sample.id.clone(),
                    })?;
                Ok(SemanticSample {
                    id: sample.id.clone(),
                    source,
                    hypothesis: sample.hypothesis.clone(),
                })
            })
            .collect::<Result<Vec<_>, MtError>>()?;
        Some(
            provider
                .score_batch(&semantic_samples)
                .map_err(|error| MtError::CometKiwiValidation(error.to_string()))?,
        )
    } else {
        None
    };

    let mut results = Vec::with_capacity(samples.len());
    for (index, sample) in samples.iter().enumerate() {
        if (config.bleu.is_some() || config.chrf.is_some() || config.chrfpp.is_some())
            && sample.references.is_empty()
        {
            return Err(MtError::MissingReference {
                sample_id: sample.id.clone(),
            });
        }
        let bleu = config
            .bleu
            .as_ref()
            .map(|metric| sentence_bleu(&sample.references, &sample.hypothesis, metric));
        let chrf = config
            .chrf
            .as_ref()
            .map(|metric| sentence_chrf(&sample.references, &sample.hypothesis, metric));
        let chrfpp = config
            .chrfpp
            .as_ref()
            .map(|metric| sentence_chrf(&sample.references, &sample.hypothesis, metric));
        let cometkiwi = cometkiwi_scores
            .as_ref()
            .and_then(|scores| scores.get(index).map(|score| score.score));
        results.push(MtSampleResult {
            id: sample.id.clone(),
            source: sample.source.clone(),
            references: sample.references.clone(),
            hypothesis: sample.hypothesis.clone(),
            bleu,
            chrf,
            chrfpp,
            metadata: sample.metadata.clone(),
            cometkiwi,
        });
    }

    let cometkiwi = cometkiwi_scores.as_ref().map(|scores| {
        scores.iter().map(|score| score.score).sum::<f64>() / scores.len().max(1) as f64
    });
    let summary = MtEvaluationSummary {
        total_samples: samples.len(),
        valid_samples: results.len(),
        bleu: config
            .bleu
            .as_ref()
            .map(|metric| corpus_bleu(samples, metric)),
        chrf: config
            .chrf
            .as_ref()
            .map(|metric| corpus_chrf(samples, metric)),
        chrfpp: config
            .chrfpp
            .as_ref()
            .map(|metric| corpus_chrf(samples, metric)),
        cometkiwi,
    };
    Ok((results, summary))
}
pub fn tokenize(text: &str, tokenizer: &BleuTokenizer, lowercase: bool) -> Vec<String> {
    let normalized = if lowercase {
        text.to_lowercase()
    } else {
        text.to_owned()
    };
    match tokenizer {
        BleuTokenizer::None => normalized.split_whitespace().map(str::to_owned).collect(),
        BleuTokenizer::ThirteenA => tokenize_thirteen_a(&normalized),
        BleuTokenizer::Zh => tokenize_zh(&normalized),
    }
}

pub fn sentence_bleu(references: &[String], hypothesis: &str, config: &BleuConfig) -> f64 {
    let references = references
        .iter()
        .map(|reference| tokenize(reference, &config.tokenizer, config.lowercase))
        .collect::<Vec<_>>();
    let hypothesis = tokenize(hypothesis, &config.tokenizer, config.lowercase);
    bleu_from_tokens(&references, &hypothesis, config)
}

pub fn corpus_bleu(samples: &[MtSample], config: &BleuConfig) -> f64 {
    let mut matches = vec![0usize; config.max_order];
    let mut totals = vec![0usize; config.max_order];
    let mut hypothesis_length = 0usize;
    let mut reference_length = 0usize;
    for sample in samples {
        let references = sample
            .references
            .iter()
            .map(|reference| tokenize(reference, &config.tokenizer, config.lowercase))
            .collect::<Vec<_>>();
        let hypothesis = tokenize(&sample.hypothesis, &config.tokenizer, config.lowercase);
        let stats = bleu_stats(&references, &hypothesis, config.max_order);
        for order in 0..config.max_order {
            matches[order] += stats.matches[order];
            totals[order] += stats.totals[order];
        }
        hypothesis_length += hypothesis.len();
        reference_length += closest_reference_length(&references, hypothesis.len());
    }
    bleu_score(
        &matches,
        &totals,
        hypothesis_length,
        reference_length,
        config,
    )
}

pub fn sentence_chrf(references: &[String], hypothesis: &str, config: &ChrfConfig) -> f64 {
    let references = references
        .iter()
        .map(|reference| normalized_chrf_tokens(reference, config))
        .collect::<Vec<_>>();
    let hypothesis = normalized_chrf_tokens(hypothesis, config);
    chrf_from_tokens(&references, &hypothesis, config)
}

pub fn corpus_chrf(samples: &[MtSample], config: &ChrfConfig) -> f64 {
    let mut matches = vec![0usize; config.char_order + config.word_order];
    let mut reference_totals = vec![0usize; matches.len()];
    let mut hypothesis_totals = vec![0usize; matches.len()];
    for sample in samples {
        let references = sample
            .references
            .iter()
            .map(|reference| normalized_chrf_tokens(reference, config))
            .collect::<Vec<_>>();
        let hypothesis = normalized_chrf_tokens(&sample.hypothesis, config);
        let stats = chrf_stats(&references, &hypothesis, config);
        for index in 0..matches.len() {
            matches[index] += stats.matches[index];
            reference_totals[index] += stats.reference_totals[index];
            hypothesis_totals[index] += stats.hypothesis_totals[index];
        }
    }
    chrf_score(&matches, &reference_totals, &hypothesis_totals, config)
}

#[derive(Default)]
struct BleuStats {
    matches: Vec<usize>,
    totals: Vec<usize>,
}

fn bleu_from_tokens(references: &[Vec<String>], hypothesis: &[String], config: &BleuConfig) -> f64 {
    let stats = bleu_stats(references, hypothesis, config.max_order);
    bleu_score(
        &stats.matches,
        &stats.totals,
        hypothesis.len(),
        closest_reference_length(references, hypothesis.len()),
        config,
    )
}

fn bleu_stats(references: &[Vec<String>], hypothesis: &[String], max_order: usize) -> BleuStats {
    let mut stats = BleuStats {
        matches: vec![0; max_order],
        totals: vec![0; max_order],
    };
    for order in 1..=max_order {
        if hypothesis.len() < order {
            continue;
        }
        stats.totals[order - 1] = hypothesis.len() - order + 1;
        let hypothesis_counts = ngram_counts(hypothesis, order);
        let mut maximum_reference_counts = HashMap::new();
        for reference in references {
            for (ngram, count) in ngram_counts(reference, order) {
                let entry = maximum_reference_counts.entry(ngram).or_insert(0);
                *entry = (*entry).max(count);
            }
        }
        stats.matches[order - 1] = hypothesis_counts
            .into_iter()
            .map(|(ngram, count)| count.min(*maximum_reference_counts.get(&ngram).unwrap_or(&0)))
            .sum();
    }
    stats
}

fn bleu_score(
    matches: &[usize],
    totals: &[usize],
    hypothesis_length: usize,
    reference_length: usize,
    config: &BleuConfig,
) -> f64 {
    if hypothesis_length == 0 {
        return 0.0;
    }
    let mut precisions = Vec::new();
    let mut smooth_factor = 1.0;
    for order in 0..config.max_order {
        if config.effective_order && totals[order] == 0 {
            continue;
        }
        if totals[order] == 0 {
            precisions.push(0.0);
            continue;
        }
        let precision = if matches[order] > 0 {
            matches[order] as f64 / totals[order] as f64
        } else {
            match config.smoothing {
                BleuSmoothing::None => 0.0,
                BleuSmoothing::Exp => {
                    smooth_factor *= 2.0;
                    1.0 / (smooth_factor * totals[order] as f64)
                }
                BleuSmoothing::Floor => 0.1 / totals[order] as f64,
            }
        };
        precisions.push(precision);
    }
    if precisions.is_empty() || precisions.contains(&0.0) {
        return 0.0;
    }
    let log_precision =
        precisions.iter().map(|value| value.ln()).sum::<f64>() / precisions.len() as f64;
    let brevity_penalty = if hypothesis_length < reference_length {
        (1.0 - reference_length as f64 / hypothesis_length as f64).exp()
    } else {
        1.0
    };
    100.0 * brevity_penalty * log_precision.exp()
}

fn closest_reference_length(references: &[Vec<String>], hypothesis_length: usize) -> usize {
    references
        .iter()
        .map(Vec::len)
        .min_by_key(|length| (length.abs_diff(hypothesis_length), *length))
        .unwrap_or(0)
}

fn ngram_counts(tokens: &[String], order: usize) -> HashMap<Vec<String>, usize> {
    let mut counts = HashMap::new();
    for window in tokens.windows(order) {
        *counts.entry(window.to_vec()).or_insert(0) += 1;
    }
    counts
}

fn normalized_chrf_tokens(text: &str, config: &ChrfConfig) -> (Vec<char>, Vec<String>) {
    let text = if config.lowercase {
        text.to_lowercase()
    } else {
        text.to_owned()
    };
    let chars = if config.include_whitespace {
        text.chars().collect()
    } else {
        text.chars()
            .filter(|character| !character.is_whitespace())
            .collect()
    };
    let words = text.split_whitespace().map(str::to_owned).collect();
    (chars, words)
}

#[derive(Default)]
struct ChrfStats {
    matches: Vec<usize>,
    reference_totals: Vec<usize>,
    hypothesis_totals: Vec<usize>,
}

fn chrf_from_tokens(
    references: &[(Vec<char>, Vec<String>)],
    hypothesis: &(Vec<char>, Vec<String>),
    config: &ChrfConfig,
) -> f64 {
    let stats = chrf_stats(references, hypothesis, config);
    chrf_score(
        &stats.matches,
        &stats.reference_totals,
        &stats.hypothesis_totals,
        config,
    )
}

fn chrf_stats(
    references: &[(Vec<char>, Vec<String>)],
    hypothesis: &(Vec<char>, Vec<String>),
    config: &ChrfConfig,
) -> ChrfStats {
    let total_orders = config.char_order + config.word_order;
    let mut stats = ChrfStats {
        matches: vec![0; total_orders],
        reference_totals: vec![0; total_orders],
        hypothesis_totals: vec![0; total_orders],
    };
    for order in 1..=config.char_order {
        let index = order - 1;
        let hypothesis_counts = char_ngram_counts(&hypothesis.0, order);
        let reference_counts = maximum_char_counts(references, order);
        stats.matches[index] = clipped_count(&hypothesis_counts, &reference_counts);
        stats.hypothesis_totals[index] = hypothesis_counts.values().sum();
        stats.reference_totals[index] = maximum_reference_total(references, order, true);
    }
    for order in 1..=config.word_order {
        let index = config.char_order + order - 1;
        let hypothesis_counts = ngram_counts(&hypothesis.1, order);
        let reference_counts = maximum_word_counts(references, order);
        stats.matches[index] = clipped_count(&hypothesis_counts, &reference_counts);
        stats.hypothesis_totals[index] = hypothesis_counts.values().sum();
        stats.reference_totals[index] = maximum_reference_total(references, order, false);
    }
    stats
}

fn chrf_score(
    matches: &[usize],
    reference_totals: &[usize],
    hypothesis_totals: &[usize],
    config: &ChrfConfig,
) -> f64 {
    let mut precision_sum = 0.0;
    let mut recall_sum = 0.0;
    let mut valid_orders = 0usize;
    for index in 0..matches.len() {
        if reference_totals[index] == 0 && hypothesis_totals[index] == 0 {
            continue;
        }
        let precision = if hypothesis_totals[index] == 0 {
            0.0
        } else {
            matches[index] as f64 / hypothesis_totals[index] as f64
        };
        let recall = if reference_totals[index] == 0 {
            0.0
        } else {
            matches[index] as f64 / reference_totals[index] as f64
        };
        precision_sum += precision;
        recall_sum += recall;
        valid_orders += 1;
    }
    if valid_orders == 0 {
        return 0.0;
    }
    let precision = precision_sum / valid_orders as f64;
    let recall = recall_sum / valid_orders as f64;
    if precision + recall == 0.0 {
        0.0
    } else {
        100.0 * (1.0 + config.beta * config.beta) * precision * recall
            / (config.beta * config.beta * precision + recall)
    }
}

fn char_ngram_counts(tokens: &[char], order: usize) -> HashMap<Vec<char>, usize> {
    let mut counts = HashMap::new();
    for window in tokens.windows(order) {
        *counts.entry(window.to_vec()).or_insert(0) += 1;
    }
    counts
}

fn maximum_char_counts(
    references: &[(Vec<char>, Vec<String>)],
    order: usize,
) -> HashMap<Vec<char>, usize> {
    let mut maximum = HashMap::new();
    for reference in references {
        for (ngram, count) in char_ngram_counts(&reference.0, order) {
            let entry = maximum.entry(ngram).or_insert(0);
            *entry = (*entry).max(count);
        }
    }
    maximum
}

fn maximum_word_counts(
    references: &[(Vec<char>, Vec<String>)],
    order: usize,
) -> HashMap<Vec<String>, usize> {
    let mut maximum = HashMap::new();
    for reference in references {
        for (ngram, count) in ngram_counts(&reference.1, order) {
            let entry = maximum.entry(ngram).or_insert(0);
            *entry = (*entry).max(count);
        }
    }
    maximum
}

fn maximum_reference_total(
    references: &[(Vec<char>, Vec<String>)],
    order: usize,
    characters: bool,
) -> usize {
    references
        .iter()
        .map(|reference| {
            if characters {
                char_ngram_counts(&reference.0, order).values().sum()
            } else {
                ngram_counts(&reference.1, order).values().sum()
            }
        })
        .max()
        .unwrap_or(0)
}

fn clipped_count<T: std::hash::Hash + Eq>(
    hypothesis: &HashMap<Vec<T>, usize>,
    reference: &HashMap<Vec<T>, usize>,
) -> usize {
    hypothesis
        .iter()
        .map(|(ngram, count)| count.min(reference.get(ngram).unwrap_or(&0)))
        .sum()
}

fn tokenize_thirteen_a(text: &str) -> Vec<String> {
    let punctuation = "!\"#$%&()*+,-/:;<=>?@[\\]^_`{|}~";
    let characters = text.chars().collect::<Vec<_>>();
    let mut output = String::with_capacity(text.len() * 2);
    for (index, character) in characters.iter().enumerate() {
        let decimal_point = *character == '.'
            && index > 0
            && index + 1 < characters.len()
            && characters[index - 1].is_ascii_digit()
            && characters[index + 1].is_ascii_digit();
        if punctuation.contains(*character) || (*character == '.' && !decimal_point) {
            output.push(' ');
            output.push(*character);
            output.push(' ');
        } else {
            output.push(*character);
        }
    }
    output.split_whitespace().map(str::to_owned).collect()
}

fn tokenize_zh(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if character.is_whitespace() {
            flush_token(&mut current, &mut tokens);
        } else if is_cjk(character) || is_punctuation(character) {
            flush_token(&mut current, &mut tokens);
            tokens.push(character.to_string());
        } else {
            current.push(character);
        }
    }
    flush_token(&mut current, &mut tokens);
    tokens
}

fn flush_token(current: &mut String, tokens: &mut Vec<String>) {
    if !current.is_empty() {
        tokens.push(std::mem::take(current));
    }
}

fn is_cjk(character: char) -> bool {
    matches!(
        character,
        '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{20000}'..='\u{2FA1F}'
    )
}

fn is_punctuation(character: char) -> bool {
    character.is_ascii_punctuation()
        || matches!(
            character,
            '\u{2000}'..='\u{206F}'
                | '\u{2E00}'..='\u{2E7F}'
                | '\u{3000}'..='\u{303F}'
                | '\u{FE10}'..='\u{FE1F}'
                | '\u{FE30}'..='\u{FE4F}'
                | '\u{FF01}'..='\u{FF65}'
        )
}

fn validate_config(config: &MtEvaluationConfig) -> Result<(), MtError> {
    if let Some(bleu) = &config.bleu {
        if !(1..=4).contains(&bleu.max_order) {
            return Err(MtError::InvalidBleuOrder);
        }
    }
    for chrf in [&config.chrf, &config.chrfpp].into_iter().flatten() {
        if chrf.char_order == 0 {
            return Err(MtError::InvalidChrfOrder);
        }
        if chrf.beta <= 0.0 {
            return Err(MtError::InvalidChrfBeta);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(reference: &str, hypothesis: &str) -> MtSample {
        MtSample {
            id: "sample".to_owned(),
            source: None,
            references: vec![reference.to_owned()],
            hypothesis: hypothesis.to_owned(),
            metadata: Default::default(),
        }
    }

    #[test]
    fn none_tokenizer_preserves_whitespace_tokenization() {
        assert_eq!(
            tokenize("I love Rust", &BleuTokenizer::None, false),
            ["I", "love", "Rust"]
        );
    }

    #[test]
    fn thirteen_a_splits_punctuation_but_keeps_decimal_numbers() {
        assert_eq!(
            tokenize("Score 3.14!", &BleuTokenizer::ThirteenA, false),
            ["Score", "3.14", "!"]
        );
    }

    #[test]
    fn zh_tokenizer_splits_cjk_and_punctuation() {
        assert_eq!(
            tokenize("我爱 Rust。", &BleuTokenizer::Zh, false),
            ["我", "爱", "Rust", "。"]
        );
    }

    #[test]
    fn bleu_exact_match_is_one_hundred() {
        let config = BleuConfig {
            smoothing: BleuSmoothing::None,
            ..BleuConfig::default()
        };
        assert!((sentence_bleu(&["a b c d".to_owned()], "a b c d", &config) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn bleu_short_exact_match_uses_effective_order() {
        let config = BleuConfig {
            tokenizer: BleuTokenizer::Zh,
            effective_order: true,
            ..BleuConfig::default()
        };
        assert!((sentence_bleu(&["回头见".to_owned()], "回头见", &config) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn bleu_uses_closest_reference_for_brevity_penalty() {
        let config = BleuConfig {
            max_order: 1,
            smoothing: BleuSmoothing::None,
            ..BleuConfig::default()
        };
        let references = vec!["a b".to_owned(), "a b c d".to_owned()];
        assert!((sentence_bleu(&references, "a b", &config) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn chrf_exact_match_is_one_hundred() {
        let config = ChrfConfig::default();
        assert!(
            (sentence_chrf(&["你好世界".to_owned()], "你好世界", &config) - 100.0).abs() < 1e-9
        );
    }

    #[test]
    fn chrfpp_can_include_word_ngrams() {
        let config = ChrfConfig {
            word_order: 2,
            ..ChrfConfig::default()
        };
        assert!(sentence_chrf(&["a small test".to_owned()], "a small test", &config) > 99.0);
    }

    #[test]
    fn multiple_references_are_supported() {
        let config = MtEvaluationConfig {
            bleu: Some(BleuConfig::default()),
            chrf: None,
            chrfpp: None,
            cometkiwi: None,
        };
        let (_, summary) = evaluate_samples(
            &[MtSample {
                references: vec!["a b".to_owned(), "a c".to_owned()],
                ..sample("a b", "a c")
            }],
            &config,
        )
        .expect("多参考评测应成功");
        assert_eq!(summary.valid_samples, 1);
    }
}
