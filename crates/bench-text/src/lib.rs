use bench_core::{AsrUnit, NormalizationConfig, UnicodeNormalizationForm};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

pub fn normalize_text(text: &str, config: &NormalizationConfig) -> String {
    let normalized = match config.unicode {
        UnicodeNormalizationForm::None => text.to_owned(),
        UnicodeNormalizationForm::Nfc => text.nfc().collect(),
        UnicodeNormalizationForm::Nfkc => text.nfkc().collect(),
    };

    let mut output = String::with_capacity(normalized.len());
    let mut previous_was_space = false;

    for character in normalized.chars() {
        if config.remove_punctuation && is_unicode_punctuation(character) {
            continue;
        }

        let character = if config.lowercase {
            character.to_lowercase().collect::<String>()
        } else {
            character.to_string()
        };

        for lowered_character in character.chars() {
            if config.ignore_spaces && lowered_character.is_whitespace() {
                continue;
            }

            if config.collapse_whitespace && lowered_character.is_whitespace() {
                if !previous_was_space {
                    output.push(' ');
                    previous_was_space = true;
                }
                continue;
            }

            previous_was_space = false;
            output.push(lowered_character);
        }
    }

    if config.trim {
        output.trim().to_owned()
    } else {
        output
    }
}

pub fn tokenize(text: &str, unit: &AsrUnit) -> Vec<String> {
    match unit {
        AsrUnit::Word => text.split_whitespace().map(str::to_owned).collect(),
        AsrUnit::Character => text
            .chars()
            .map(|character| character.to_string())
            .collect(),
        AsrUnit::Grapheme => text.graphemes(true).map(str::to_owned).collect(),
    }
}

fn is_unicode_punctuation(character: char) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 中文按_unicode_字符切分而不是按字节切分() {
        let units = tokenize("我爱代码", &AsrUnit::Character);
        assert_eq!(units, ["我", "爱", "代", "码"]);
        assert_eq!(units.len(), 4);
    }

    #[test]
    fn 英文按空白切分单词() {
        let units = tokenize("I  love\tRust", &AsrUnit::Word);
        assert_eq!(units, ["I", "love", "Rust"]);
    }

    #[test]
    fn 可见字素不会拆开组合字符() {
        let units = tokenize("e\u{301}", &AsrUnit::Grapheme);
        assert_eq!(units, ["e\u{301}"]);
    }

    #[test]
    fn 正规化可以合并_unicode_组合形式() {
        let output = normalize_text(
            "e\u{301}",
            &NormalizationConfig {
                unicode: UnicodeNormalizationForm::Nfc,
                ..NormalizationConfig::default()
            },
        );
        assert_eq!(output, "é");
    }

    #[test]
    fn 正规化可以合并连续空白() {
        let output = normalize_text("  我\t爱  Rust ", &NormalizationConfig::default());
        assert_eq!(output, "我 爱 Rust");
    }
}
