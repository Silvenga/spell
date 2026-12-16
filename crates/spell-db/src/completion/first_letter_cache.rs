use crate::{LexicalId, LexicalRange, Lexicon};
use spell_text::LookupKey;
use std::array;

#[derive(Debug)]
pub enum GlobalCandidates<'a> {
    /// Up to the requested limit, by descending frequency then ascending lexical ID.
    Ranked(&'a [LexicalId]),
    /// All matches in lexical order. The caller ranks them before applying the limit.
    Range(LexicalRange),
}

#[derive(Debug)]
pub struct FirstLetterCache {
    letters: [Letter; 26],
    capacity: usize,
}

impl FirstLetterCache {
    pub fn new(lexicon: &Lexicon, capacity: usize) -> Self {
        let frequency = |id| lexicon.frequency(id).expect("ID from the same lexicon");
        let letters = array::from_fn(|index| {
            let letter = char::from(b'a' + index as u8);
            let range = lexicon.prefix_range(&LookupKey::new(&letter.to_string()));
            if capacity == 0 {
                return Letter {
                    range,
                    ranked: Vec::new(),
                };
            }
            let mut ranked = Vec::with_capacity(range.iter().len().min(capacity.saturating_add(1)));
            for id in range.iter() {
                let count = frequency(id);
                // IDs arrive in ascending order, so existing ties stay ahead of this ID.
                let position = ranked.partition_point(|&other| frequency(other) >= count);
                if position < capacity {
                    ranked.insert(position, id);
                    ranked.truncate(capacity);
                }
            }
            Letter { range, ranked }
        });
        Self { letters, capacity }
    }

    pub fn candidates(
        &self,
        lexicon: &Lexicon,
        prefix: &LookupKey,
        limit: usize,
    ) -> GlobalCandidates<'_> {
        if limit == 0 {
            return GlobalCandidates::Ranked(&[]);
        }
        let [letter @ b'a'..=b'z'] = prefix.as_str().as_bytes() else {
            return GlobalCandidates::Range(lexicon.prefix_range(prefix));
        };
        let entry = &self.letters[usize::from(letter - b'a')];
        if limit > self.capacity {
            return GlobalCandidates::Range(entry.range.clone());
        }
        GlobalCandidates::Ranked(&entry.ranked[..limit.min(entry.ranked.len())])
    }
}

#[derive(Debug)]
struct Letter {
    range: LexicalRange,
    ranked: Vec<LexicalId>,
}

#[cfg(all(test, feature = "writer"))]
mod tests {
    use super::*;
    use crate::{CompletionBuilder, CompletionIndex, LexiconBuilder};
    use std::cmp::Reverse;

    #[test]
    fn when_the_limit_is_at_most_ten_then_cached_ids_should_match_exhaustive_ranking() {
        let words = [
            ("a", 0),
            ("fan", 31),
            ("fast", 0),
            ("field", 42),
            ("fig", 30),
            ("filming", 53),
            ("first", 100),
            ("flight", 234),
            ("flower", 18),
            ("fluid", 18),
            ("for", 500),
            ("four", 80),
            ("from", 120),
            ("zoo", u32::MAX),
        ]
        .map(|(word, count)| (LookupKey::new(word), count));
        let inventory =
            LexiconBuilder::build(words.iter().map(|(key, count)| (key, *count))).unwrap();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let bytes = CompletionBuilder::build(&lexicon, [], []).unwrap();
        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();

        for letter in 'a'..='z' {
            let prefix = LookupKey::new(&letter.to_string());
            let mut expected: Vec<_> = lexicon.prefix_range(&prefix).iter().collect();
            expected.sort_by_key(|&id| (Reverse(lexicon.frequency(id).unwrap()), id));
            for limit in 0..=10 {
                let GlobalCandidates::Ranked(ids) = index.global(&lexicon, &prefix, limit) else {
                    panic!("expected ranked IDs for {letter} with limit {limit}");
                };

                assert_eq!(ids, &expected[..limit.min(expected.len())]);
            }
        }
    }

    #[test]
    fn when_capacity_is_overridden_then_only_requests_within_it_should_use_ranked_ids() {
        let words = ["fan", "fig", "film", "fin", "fit", "fly", "fog"].map(LookupKey::new);
        let inventory = LexiconBuilder::build(words.iter().map(|key| (key, 1))).unwrap();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let bytes = CompletionBuilder::build(&lexicon, [], []).unwrap();
        let prefix = LookupKey::new("f");
        let expected: Vec<_> = lexicon.prefix_range(&prefix).iter().collect();

        for capacity in [0, 5, 6, usize::MAX] {
            let index =
                CompletionIndex::open_with_cache_capacity(&lexicon, bytes.clone(), None, capacity)
                    .unwrap();

            let GlobalCandidates::Ranked(ids) = index.global(&lexicon, &prefix, capacity) else {
                panic!("expected ranked IDs at capacity {capacity}");
            };
            assert_eq!(ids, &expected[..capacity.min(expected.len())]);
            if let Some(limit) = capacity.checked_add(1) {
                let GlobalCandidates::Range(range) = index.global(&lexicon, &prefix, limit) else {
                    panic!("expected full range above capacity {capacity}");
                };
                assert!(range.iter().eq(expected.iter().copied()));
            }
        }
    }

    #[test]
    fn when_the_cache_does_not_apply_then_global_should_return_the_full_lexical_range() {
        let words = [
            "fan", "fast", "field", "fig", "film", "fin", "fit", "fly", "fog", "for", "four",
            "from", "\u{f8}re",
        ]
        .map(LookupKey::new);
        let inventory = LexiconBuilder::build(words.iter().map(|key| (key, 1))).unwrap();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let bytes = CompletionBuilder::build(&lexicon, [], []).unwrap();
        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();

        for (text, limit) in [("f", 11), ("fi", 1), ("", 5), ("\u{f8}", 5)] {
            let prefix = LookupKey::new(text);
            let GlobalCandidates::Range(range) = index.global(&lexicon, &prefix, limit) else {
                panic!("expected full range for {text:?} with limit {limit}");
            };

            assert!(range.iter().eq(lexicon.prefix_range(&prefix).iter()));
        }
    }
}
