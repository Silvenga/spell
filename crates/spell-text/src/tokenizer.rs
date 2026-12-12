use crate::LookupKey;
use crate::normalized_text::NormalizedText;
use std::ops::Range;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// A word and its location before normalization.
#[derive(Debug, PartialEq, Eq)]
pub struct Token {
    key: LookupKey,
    range: Range<usize>,
    continues_phrase: bool,
}

impl Token {
    pub fn key(&self) -> &LookupKey {
        &self.key
    }

    pub fn into_key(self) -> LookupKey {
        self.key
    }

    /// Zero-based, half-open UTF-8 byte range in the original input.
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// True only when whitespace alone separates consecutive words after normalization.
    pub fn continues_phrase(&self) -> bool {
        self.continues_phrase
    }
}

/// Iterates over one sentence or query. Start a new iterator for each corpus row.
pub struct Tokenizer<'a> {
    text: NormalizedText<'a>,
    offset: usize,
}

impl<'a> Tokenizer<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text: NormalizedText::new(text),
            offset: 0,
        }
    }
}

impl Iterator for Tokenizer<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        let mut chars = self.text.scan_text()[self.offset..].char_indices();
        let mut continues_phrase = self.offset != 0;
        let start = loop {
            let (index, c) = chars.next()?;
            if is_word_char(c) {
                break self.offset + index;
            }
            if !c.is_whitespace() {
                continues_phrase = false;
            }
        };

        let mut end = self.offset + chars.offset();
        for (index, c) in chars {
            let index = self.offset + index;
            // Only extend past an apostrophe once another word character follows it.
            if c == '\'' && index == end {
                continue;
            }
            if !is_word_char(c) {
                break;
            }
            end = index + c.len_utf8();
        }

        self.offset = end;
        let (key, range) = self.text.extract(start..end);
        Some(Token {
            key,
            range,
            continues_phrase,
        })
    }
}

fn is_word_char(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }

    matches!(
        c.general_category(),
        GeneralCategory::UppercaseLetter
            | GeneralCategory::LowercaseLetter
            | GeneralCategory::TitlecaseLetter
            | GeneralCategory::ModifierLetter
            | GeneralCategory::OtherLetter
            | GeneralCategory::LetterNumber
            | GeneralCategory::OtherNumber
    )
}

#[cfg(test)]
mod tests {
    use super::Tokenizer;
    use std::ops::Range;

    #[test]
    fn when_accents_change_length_then_ranges_should_include_original_marks() {
        let text = "Résumé’s  re\u{301}sume\u{301}";

        let tokens = words(text);

        assert_eq!(
            tokens,
            [
                ("resume's".into(), 0..12, false),
                ("resume".into(), 14..24, true)
            ]
        );
    }

    #[test]
    fn when_apostrophes_separate_letters_then_only_internal_ones_should_stay() {
        let text = "'can't' dogs’ rock’n’roll a''b";

        let tokens = words(text);

        assert_eq!(
            tokens,
            [
                ("can't".into(), 1..6, false),
                ("dogs".into(), 8..12, false),
                ("rock'n'roll".into(), 16..31, false),
                ("a".into(), 32..33, true),
                ("b".into(), 35..36, false),
            ]
        );
    }

    #[test]
    fn when_marks_surround_an_apostrophe_then_the_word_should_remain_whole() {
        let text = "cafe\u{301}’\u{301}s — next";

        let tokens = words(text);

        assert_eq!(
            tokens,
            [
                ("cafe's".into(), 0..12, false),
                ("next".into(), 17..21, false)
            ]
        );
    }

    #[test]
    fn when_numbers_occur_then_only_decimal_digits_should_break_words() {
        let text = "ab_12cd٣e Ⅵ²";

        let tokens = words(text);

        assert_eq!(
            tokens,
            [
                ("ab".into(), 0..2, false),
                ("cd".into(), 5..7, false),
                ("e".into(), 9..10, false),
                ("ⅵ²".into(), 11..16, true),
            ]
        );
    }

    #[test]
    fn when_normalization_changes_boundaries_then_tokens_should_follow_the_normalized_text() {
        // Tamil AU decomposes into a letter and a spacing mark. Greek sigma
        // lowercases using the following letter across the period.
        let text = "AஔB ΟΣ.Α";

        let tokens = words(text);

        assert_eq!(
            tokens,
            [
                ("aஒ".into(), 0..4, false),
                ("b".into(), 4..5, false),
                ("οσ".into(), 6..10, true),
                ("α".into(), 11..13, false),
            ]
        );
    }

    #[test]
    fn when_words_are_separated_by_whitespace_then_the_phrase_should_continue() {
        let text = "   quuxword\u{a0}\t  time of. flight!";

        let tokens = words(text);

        assert_eq!(
            tokens,
            [
                ("quuxword".into(), 3..11, false),
                ("time".into(), 16..20, true),
                ("of".into(), 21..23, true),
                ("flight".into(), 25..31, false),
            ]
        );
    }

    #[test]
    fn when_sentence_rows_change_then_context_should_reset() {
        let rows = ["time of", " flight"];

        let continuation: Vec<_> = rows
            .into_iter()
            .flat_map(Tokenizer::new)
            .map(|token| token.continues_phrase())
            .collect();

        assert_eq!(continuation, [false, true, false]);
    }

    #[test]
    fn when_ascii_separators_vary_then_only_whitespace_should_preserve_context() {
        let text = "Time, of F; DON'T 123 stop_now";

        let tokens = words(text);

        assert_eq!(
            tokens,
            [
                ("time".into(), 0..4, false),
                ("of".into(), 6..8, false),
                ("f".into(), 9..10, true),
                ("don't".into(), 12..17, false),
                ("stop".into(), 22..26, false),
                ("now".into(), 27..30, false),
            ]
        );
    }

    #[test]
    fn when_a_key_expands_then_later_ranges_should_still_select_original_words() {
        let text = "한 Résumé f";

        let originals: Vec<_> = Tokenizer::new(text)
            .map(|token| &text[token.range()])
            .collect();

        assert_eq!(originals, ["한", "Résumé", "f"]);
    }

    #[test]
    fn when_input_has_no_words_then_tokenization_should_yield_nothing() {
        for text in ["", " \t", "— 3_4 '’", "\u{301}"] {
            assert_eq!(Tokenizer::new(text).next(), None);
        }
    }

    fn words(text: &str) -> Vec<(String, Range<usize>, bool)> {
        Tokenizer::new(text)
            .map(|token| {
                (
                    token.key().as_str().to_owned(),
                    token.range(),
                    token.continues_phrase(),
                )
            })
            .collect()
    }
}
