use crate::anchor::Anchor;
use spell_text::{LookupKey, Token, Tokenizer};
use std::ops::Range;

#[derive(Debug, PartialEq, Eq)]
pub struct Query<'a> {
    active: LookupKey,
    anchor: Anchor,
    input: &'a str,
    replacement: Range<usize>,
}

impl<'a> Query<'a> {
    pub fn parse(input: &'a str) -> Option<Self> {
        let trimmed = input.trim_end();
        if trimmed.is_empty() {
            return None;
        }

        let mut anchor = Anchor::None;
        let mut last: Option<Token> = None;
        for token in Tokenizer::new(trimmed) {
            anchor = match last {
                Some(previous) if token.continues_phrase() => anchor.advance(previous.into_key()),
                _ => Anchor::None,
            };
            last = Some(token);
        }

        if trimmed.len() < input.len() {
            let anchor = match last {
                Some(word) if word.range().end == trimmed.len() => anchor.advance(word.into_key()),
                _ => Anchor::None,
            };
            return Some(Self {
                active: LookupKey::new(""),
                anchor,
                input,
                replacement: input.len()..input.len(),
            });
        }

        let word = last?;
        let range = word.range();
        let original = &input[range.start..];
        let active = match &input[range.end..] {
            "" => word.into_key(),
            "'" | "’" => LookupKey::new(original),
            _ => return None,
        };

        Some(Self {
            active,
            anchor,
            input,
            replacement: range.start..input.len(),
        })
    }

    pub fn active(&self) -> &LookupKey {
        &self.active
    }

    pub fn anchor(&self) -> &Anchor {
        &self.anchor
    }

    pub fn original(&self) -> &'a str {
        &self.input[self.replacement()]
    }

    pub fn preceding_text(&self) -> &'a str {
        &self.input[..self.replacement.start]
    }

    /// Zero-based, half-open UTF-8 byte range in the original input. An empty
    /// range inserts the next word after all trailing whitespace.
    pub fn replacement(&self) -> Range<usize> {
        self.replacement.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spell_text::LookupKey;

    #[test]
    fn when_input_is_empty_or_whitespace_then_parsing_should_return_no_query() {
        for input in ["", "   ", "\t\n\u{a0}"] {
            assert_eq!(Query::parse(input), None);
        }
    }

    #[test]
    fn when_case_is_mixed_then_the_original_word_should_remain_available() {
        let input = "Syncorized";

        let query = Query::parse(input).unwrap();

        assert_eq!(query.original(), input);
        assert_eq!(query.active().as_str(), "syncorized");
        assert_eq!(query.anchor(), &Anchor::None);
        assert_eq!(query.replacement(), 0..10);
    }

    #[test]
    fn when_a_prefix_has_a_two_word_anchor_then_replacement_should_change_only_the_prefix() {
        let mut input = String::from("time of f");

        let query = Query::parse(&input).unwrap();

        assert_eq!(
            query,
            Query {
                active: LookupKey::new("f"),
                anchor: Anchor::Two(LookupKey::new("time"), LookupKey::new("of")),
                input: &input,
                replacement: 8..9,
            }
        );
        input.replace_range(query.replacement(), "flight");
        assert_eq!(input, "time of flight");
    }

    #[test]
    fn when_a_phrase_is_long_then_the_anchor_should_keep_the_two_nearest_words_in_order() {
        let input = "the Quuxword\tRÉSUMÉ f";

        let query = Query::parse(input).unwrap();

        assert_eq!(
            query.anchor(),
            &Anchor::Two(LookupKey::new("quuxword"), LookupKey::new("resume"))
        );
    }

    #[test]
    fn when_a_boundary_interrupts_a_phrase_then_only_later_words_should_anchor_the_query() {
        for input in ["time, of f", "time. of f", "time 42 of f", "time_of f"] {
            let query = Query::parse(input).unwrap();

            assert_eq!(query.anchor(), &Anchor::One(LookupKey::new("of")));
        }
    }

    #[test]
    fn when_input_ends_at_a_boundary_then_parsing_should_return_no_query() {
        for input in ["time of.", "word123", "word_", "don''", "’", "time of ’"] {
            assert_eq!(Query::parse(input), None);
        }
    }

    #[test]
    fn when_whitespace_follows_a_boundary_then_the_prefix_should_have_no_anchor() {
        for input in ["time of. ", "word123\t", "! "] {
            let query = Query::parse(input).unwrap();

            assert_eq!(
                query,
                Query {
                    active: LookupKey::new(""),
                    anchor: Anchor::None,
                    input,
                    replacement: input.len()..input.len(),
                }
            );
        }
    }

    #[test]
    fn when_whitespace_follows_a_word_then_completion_should_insert_after_it() {
        let mut input = String::from("the time of \t\u{a0}");

        let query = Query::parse(&input).unwrap();

        assert_eq!(
            query,
            Query {
                active: LookupKey::new(""),
                anchor: Anchor::Two(LookupKey::new("time"), LookupKey::new("of")),
                input: &input,
                replacement: input.len()..input.len(),
            }
        );
        input.replace_range(query.replacement(), "flight");
        assert_eq!(input, "the time of \t\u{a0}flight");
    }

    #[test]
    fn when_an_apostrophe_ends_a_word_then_replacement_should_include_it() {
        for word in ["Don'", "Don’"] {
            let mut input = format!("Please {word}");

            let query = Query::parse(&input).unwrap();

            assert_eq!(query.original(), word);
            assert_eq!(query.active().as_str(), "don'");
            assert_eq!(query.anchor(), &Anchor::One(LookupKey::new("please")));
            input.replace_range(query.replacement(), "Don’t");
            assert_eq!(input, "Please Don’t");
        }
    }

    #[test]
    fn when_unicode_lengths_change_then_replacement_should_use_original_bytes() {
        let mut input = String::from("한 Résumé Re\u{301}sume\u{301}");

        let query = Query::parse(&input).unwrap();

        assert_eq!(query.active().as_str(), "resume");
        assert_eq!(query.original(), "Re\u{301}sume\u{301}");
        assert_eq!(query.replacement(), 13..23);
        input.replace_range(query.replacement(), "review");
        assert_eq!(input, "한 Résumé review");
    }
}
