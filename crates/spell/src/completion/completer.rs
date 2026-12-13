use crate::anchor::Anchor;
use crate::completion::{Candidate, Ranking, Tier};
use crate::query::Query;
use spell_db::{CompletionIndex, ContinuationBucket, GlobalCandidates, LexicalId, Lexicon};
use spell_text::LookupKey;

pub struct Completer<'a> {
    lexicon: &'a Lexicon,
    index: &'a CompletionIndex,
    prefix: &'a LookupKey,
    two_words: Option<ContinuationBucket<'a>>,
    one_word: Option<ContinuationBucket<'a>>,
}

impl<'a> Completer<'a> {
    pub fn new(lexicon: &'a Lexicon, index: &'a CompletionIndex, query: &'a Query<'_>) -> Self {
        let (two_words, one_word) = match query.anchor() {
            Anchor::None => (None, None),
            Anchor::One(latest) => (None, index.bucket(None, latest)),
            Anchor::Two(older, latest) => (
                index.bucket(Some(older), latest),
                index.bucket(None, latest),
            ),
        };
        Self {
            lexicon,
            index,
            prefix: query.active(),
            two_words,
            one_word,
        }
    }

    pub fn complete(&self, limit: usize) -> Vec<Candidate> {
        if limit == 0 {
            return Vec::new();
        }

        let mut ranking = Ranking::new(limit);
        if self.two_words.is_some() || self.one_word.is_some() {
            let range = self.lexicon.prefix_range(self.prefix);
            if let Some(bucket) = &self.two_words {
                ranking.fill(
                    bucket
                        .matches(&range)
                        .map(|(id, count)| self.candidate(id, Tier::TwoWords(count))),
                );
            }
            if !ranking.is_full()
                && let Some(bucket) = &self.one_word
            {
                ranking.fill(
                    bucket
                        .matches(&range)
                        .map(|(id, count)| self.candidate(id, Tier::OneWord(count))),
                );
            }
        }

        if !ranking.is_full() {
            let global = |id| self.candidate(id, Tier::Global);
            match self.index.global(self.lexicon, self.prefix, limit) {
                GlobalCandidates::Ranked(ids) => ranking.fill(ids.iter().copied().map(global)),
                GlobalCandidates::Range(range) => ranking.fill(range.iter().map(global)),
            }
        }
        ranking.into_ranked()
    }

    pub fn tier(&self, id: LexicalId) -> Tier {
        if let Some(count) = self.two_words.as_ref().and_then(|bucket| bucket.count(id)) {
            return Tier::TwoWords(count);
        }
        if let Some(count) = self.one_word.as_ref().and_then(|bucket| bucket.count(id)) {
            return Tier::OneWord(count);
        }
        Tier::Global
    }

    fn candidate(&self, id: LexicalId, tier: Tier) -> Candidate {
        Candidate {
            id,
            tier,
            frequency: self
                .lexicon
                .frequency(id)
                .expect("ID from the same lexicon"),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::completion::{Candidate, Completer, Tier};
    use crate::query::Query;
    use spell_db::{CompletionBuilder, CompletionIndex, Lexicon, LexiconBuilder};
    use spell_text::LookupKey;
    use std::cmp::Reverse;

    #[test]
    fn when_a_prefix_has_no_context_then_cached_and_full_ranges_should_rank_by_frequency() {
        let words = [
            ("a", 6),
            ("fast", 0),
            ("filming", 53),
            ("flight", 234),
            ("flower", 18),
            ("fluid", 18),
            ("for", 500),
        ]
        .map(|(word, count)| (LookupKey::new(word), count));
        let inventory =
            LexiconBuilder::build(words.iter().map(|(key, count)| (key, *count))).unwrap();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let bytes = CompletionBuilder::build(&lexicon, [], []).unwrap();
        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();

        for (input, limit, expected) in [
            ("f", 3, &["for", "flight", "filming"][..]),
            (
                "f",
                6,
                &["for", "flight", "filming", "flower", "fluid", "fast"],
            ),
            ("fl", 2, &["flight", "flower"]),
            (". ", 1, &["for"]),
            ("x", 5, &[]),
        ] {
            let query = Query::parse(input).unwrap();
            let results = Completer::new(&lexicon, &index, &query).complete(limit);

            let words: Vec<_> = results
                .iter()
                .map(|result| lexicon.word(result.id).unwrap())
                .collect();
            assert_eq!(words, expected, "{input:?}, limit {limit}");
        }
    }

    #[test]
    fn when_tiers_overlap_then_refill_should_keep_the_strongest_evidence_for_each_word() {
        let [flight, filming, four, fluid, for_word] =
            ["flight", "filming", "four", "fluid", "for"].map(LookupKey::new);
        let inventory = LexiconBuilder::build([
            (&flight, 234),
            (&filming, 53),
            (&four, 80),
            (&fluid, 18),
            (&for_word, 500),
        ])
        .unwrap();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let of_flight = ["of", "flight"].map(LookupKey::new);
        let of_four = ["of", "four"].map(LookupKey::new);
        let of_for = ["of", "for"].map(LookupKey::new);
        let time_of_flight = ["time", "of", "flight"].map(LookupKey::new);
        let time_of_filming = ["time", "of", "filming"].map(LookupKey::new);
        let bytes = CompletionBuilder::build(
            &lexicon,
            [(&of_flight, 8), (&of_four, 20), (&of_for, 3)],
            [(&time_of_flight, 2), (&time_of_filming, 2)],
        )
        .unwrap();
        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();
        let expected = [
            ("flight", Tier::TwoWords(2), 234),
            ("filming", Tier::TwoWords(2), 53),
            ("four", Tier::OneWord(20), 80),
            ("for", Tier::OneWord(3), 500),
            ("fluid", Tier::Global, 18),
        ]
        .map(|(word, tier, frequency)| Candidate {
            id: lexicon.id(&LookupKey::new(word)).unwrap(),
            tier,
            frequency,
        });

        for input in ["time of f", "time of "] {
            let query = Query::parse(input).unwrap();
            let results = Completer::new(&lexicon, &index, &query).complete(5);

            assert_eq!(results, expected);
        }
    }

    #[test]
    fn when_context_has_no_match_then_completion_should_try_the_next_tier() {
        let [flight, fluid, for_word] = ["flight", "fluid", "for"].map(LookupKey::new);
        let inventory =
            LexiconBuilder::build([(&flight, 234), (&fluid, 18), (&for_word, 500)]).unwrap();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let of_fluid = ["of", "fluid"].map(LookupKey::new);
        let time_of_flight = ["time", "of", "flight"].map(LookupKey::new);
        let bytes =
            CompletionBuilder::build(&lexicon, [(&of_fluid, 3)], [(&time_of_flight, 2)]).unwrap();
        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();

        for (input, word, tier) in [
            ("quorvex of f", "fluid", Tier::OneWord(3)),
            ("time quorvex f", "for", Tier::Global),
            ("time of flu", "fluid", Tier::OneWord(3)),
        ] {
            let query = Query::parse(input).unwrap();
            let results = Completer::new(&lexicon, &index, &query).complete(1);

            assert_eq!(lexicon.word(results[0].id), Some(word));
            assert_eq!(results[0].tier, tier);
        }
    }

    #[test]
    fn when_the_limit_varies_then_results_should_match_exhaustive_ordering() {
        // Word, unigram count, count after "of", count after "time of".
        let rows = [
            ("a", 700, 4, 1),
            ("fast", 0, 0, 0),
            ("filming", 53, 4, 2),
            ("flight", 234, 8, 2),
            ("flora", 18, 0, 0),
            ("flower", 18, 0, 0),
            ("fluid", 18, 3, 0),
            ("for", 500, 0, 0),
            ("four", 80, 20, 0),
        ];
        let words = rows.map(|(word, count, _, _)| (LookupKey::new(word), count));
        let inventory =
            LexiconBuilder::build(words.iter().map(|(key, count)| (key, *count))).unwrap();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let pairs = rows.map(|(word, _, count, _)| (["of", word].map(LookupKey::new), count));
        let triples =
            rows.map(|(word, _, _, count)| (["time", "of", word].map(LookupKey::new), count));
        let bytes = CompletionBuilder::build(
            &lexicon,
            pairs
                .iter()
                .filter(|(_, count)| *count > 0)
                .map(|(keys, count)| (keys, *count)),
            triples
                .iter()
                .filter(|(_, count)| *count > 0)
                .map(|(keys, count)| (keys, *count)),
        )
        .unwrap();
        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();

        for (input, depth, prefix) in [
            ("f", 0, "f"),
            ("of f", 1, "f"),
            ("TIME OF F", 2, "f"),
            ("time of fl", 2, "fl"),
            ("time of ", 2, ""),
        ] {
            let query = Query::parse(input).unwrap();
            let completer = Completer::new(&lexicon, &index, &query);
            let mut expected = Vec::new();
            for (word, frequency, one, two) in rows {
                if !word.starts_with(prefix) {
                    continue;
                }
                let tier = if depth == 2 && two > 0 {
                    Tier::TwoWords(two)
                } else if depth >= 1 && one > 0 {
                    Tier::OneWord(one)
                } else {
                    Tier::Global
                };
                let id = lexicon.id(&LookupKey::new(word)).unwrap();
                expected.push(Candidate {
                    id,
                    tier,
                    frequency,
                });
            }
            expected.sort_by_key(|candidate| {
                let context = match candidate.tier {
                    Tier::TwoWords(count) => (2, count),
                    Tier::OneWord(count) => (1, count),
                    Tier::Global => (0, 0),
                };
                (Reverse(context), Reverse(candidate.frequency), candidate.id)
            });

            for limit in [0, 1, 2, 3, 4, 5, 6, 10, usize::MAX] {
                let results = completer.complete(limit);

                assert_eq!(
                    results,
                    expected[..limit.min(expected.len())],
                    "{input:?}, limit {limit}"
                );
            }
        }
    }
}
