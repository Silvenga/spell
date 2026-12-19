use crate::completion::{self, Completer, Tier};
use crate::corrections::{Candidate, CorrectionSearch};
use spell_db::LexicalId;
use std::cmp::Reverse;
use std::collections::BTreeSet;

pub enum Selection {
    Exact(completion::Candidate),
    Capped {
        candidate: Candidate,
        tier: Tier,
        half_edits: i64,
    },
    Conventional(Candidate),
}

impl Selection {
    pub fn id(&self) -> LexicalId {
        match self {
            Self::Exact(candidate) => candidate.id,
            Self::Capped { candidate, .. } | Self::Conventional(candidate) => candidate.id,
        }
    }
}

pub struct SuggestionRanking {
    candidates: Vec<Candidate>,
    conventional: usize,
    capped: Vec<(Score, usize)>,
}

impl SuggestionRanking {
    pub fn new(search: &mut CorrectionSearch, completer: &Completer) -> Self {
        let mut candidates = search.rank();
        // Prefix-only candidates are appended after the conventional ranking.
        let conventional = candidates.len();
        search.merge_prefixes(&mut candidates);
        search.score(&mut candidates);
        Self::rerank(&mut candidates[..conventional], |candidate| {
            Some((candidate.mapped, Tier::Global, candidate.channel?.whole))
        });

        let mut capped: Vec<_> = candidates
            .iter()
            .enumerate()
            .filter(|(_, candidate)| candidate.distances.prefix != 0)
            .map(|(index, candidate)| (Score::new(candidate, completer.tier(candidate.id)), index))
            .collect();
        capped.sort_unstable();
        Self::rerank(&mut capped, |(score, index)| {
            let candidate = candidates[*index];
            let tier = score.context.0;
            let preference = if candidate.mapped { tier } else { Tier::Global };
            Some((
                candidate.mapped,
                preference,
                candidate.channel?.contextual(tier),
            ))
        });
        Self {
            candidates,
            conventional,
            capped,
        }
    }

    // Keep unsupported words in their baseline slots. Sorting only comparable
    // scores preserves transitivity, with baseline order breaking exact ties.
    fn rerank<T: Copy>(items: &mut [T], key: impl Fn(&T) -> Option<(bool, Tier, f64)>) {
        let mut slots = Vec::new();
        let mut scored = Vec::new();
        for item in items {
            if let Some(score) = key(item) {
                scored.push((score, *item));
                slots.push(item);
            }
        }
        scored.sort_by(|(a, _), (b, _)| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| b.2.total_cmp(&a.2))
        });
        for (slot, (_, item)) in slots.into_iter().zip(scored) {
            *slot = item;
        }
    }

    pub fn refill(self, selected: &mut Vec<Selection>, limit: usize) {
        let mut seen: BTreeSet<_> = selected.iter().map(Selection::id).collect();
        let mut capped = self.capped.into_iter();
        let mut conventional = self.candidates[..self.conventional].iter();
        while selected.len() < limit {
            let before = selected.len();
            if let Some((score, index)) = capped.find(|(score, _)| seen.insert(score.id)) {
                selected.push(Selection::Capped {
                    candidate: self.candidates[index],
                    tier: score.context.0,
                    half_edits: score.half_edits,
                });
            }
            if selected.len() == limit {
                break;
            }
            if let Some(candidate) = conventional.find(|candidate| seen.insert(candidate.id)) {
                selected.push(Selection::Conventional(*candidate));
            }
            if selected.len() == before {
                break;
            }
        }
    }
}

// Derived ordering applies the tie-breakers in field order, lowest score first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Score {
    unmapped: bool,
    half_edits: i64,
    context: Reverse<Tier>,
    different_sound: bool,
    frequency: Reverse<u32>,
    id: LexicalId,
}

impl Score {
    fn new(candidate: &Candidate, tier: Tier) -> Self {
        let full = candidate.distances.full as i64 * 2;
        let prefix = candidate.distances.prefix as i64 * 2 + 1;
        let bonus = match tier {
            Tier::TwoWords(_) => 3,
            Tier::OneWord(_) => 2,
            Tier::Global => 0,
        };
        Self {
            unmapped: !candidate.mapped,
            half_edits: full.min(prefix) - bonus,
            context: Reverse(tier),
            different_sound: !candidate.shared_sound,
            frequency: Reverse(candidate.frequency),
            id: candidate.id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corrections::Fixture;
    use crate::query::Query;
    use spell_db::{CompletionBuilder, CompletionIndex};
    use spell_text::LookupKey;

    #[test]
    fn when_some_scores_are_unavailable_then_ranking_should_preserve_slots_and_ties() {
        let mut baseline = ["low", "unsupported", "equal a", "equal b"];

        SuggestionRanking::rerank(&mut baseline, |word| {
            let score = match *word {
                "unsupported" => return None,
                "low" => 0.0,
                _ => 1.0,
            };
            Some((false, Tier::Global, score))
        });

        assert_eq!(baseline, ["equal a", "unsupported", "equal b", "low"]);
    }

    #[test]
    fn when_sources_overlap_then_capped_ranking_should_keep_mappings_and_unique_rivals() {
        let (lexicon, index) = Fixture::new(
            [("flix", 1), ("fix", 2), ("flight", 3), ("flights", 4)],
            [("flix", "flight")],
        )
        .open();
        let bytes = CompletionBuilder::build(&lexicon, [], []).unwrap();
        let completion = CompletionIndex::open(&lexicon, bytes, None).unwrap();
        let query = Query::parse("flix").unwrap();
        let mut search = CorrectionSearch::new(&lexicon, &index, &query);
        let completer = Completer::new(&lexicon, &completion, &query);
        let [flix, fix, flight, flights] = ["flix", "fix", "flight", "flights"]
            .map(|word| lexicon.id(&LookupKey::new(word)).unwrap());

        let ranking = SuggestionRanking::new(&mut search, &completer);

        assert!(
            ranking.candidates[..ranking.conventional]
                .iter()
                .map(|c| c.id)
                .eq([flight, flix, fix])
        );
        assert!(
            ranking
                .capped
                .iter()
                .map(|(score, _)| score.id)
                .eq([flight, fix, flights])
        );
    }

    #[test]
    fn when_context_varies_by_target_then_each_word_should_use_its_longest_match() {
        let (lexicon, index) = Fixture::new([("history", 100), ("mystery", 1)], []).open();
        let [cold, murder, history, mystery] =
            ["cold", "murder", "history", "mystery"].map(LookupKey::new);
        let bytes = CompletionBuilder::build(
            &lexicon,
            [([&murder, &mystery], 5)],
            [([&cold, &murder, &history], 1)],
        )
        .unwrap();
        let completion = CompletionIndex::open(&lexicon, bytes, None).unwrap();
        let [history, mystery] = [history, mystery].map(|word| lexicon.id(&word).unwrap());

        for (input, expected) in [
            ("murder mistory", [mystery, history]),
            ("cold murder mistory", [history, mystery]),
        ] {
            let query = Query::parse(input).unwrap();
            let mut search = CorrectionSearch::new(&lexicon, &index, &query);
            let completer = Completer::new(&lexicon, &completion, &query);

            let ranking = SuggestionRanking::new(&mut search, &completer);

            assert_eq!(completer.tier(mystery), Tier::OneWord(5));
            assert!(
                ranking.candidates[..ranking.conventional]
                    .iter()
                    .map(|c| c.id)
                    .eq([history, mystery])
            );
            assert!(
                ranking
                    .capped
                    .iter()
                    .map(|(score, _)| score.id)
                    .eq(expected)
            );
        }
    }

    #[test]
    fn when_a_suffix_is_untyped_then_scoring_should_charge_half_an_edit_before_context() {
        let (lexicon, index) = Fixture::new([("flight", 1), ("flights", 2)], []).open();
        let query = Query::parse("fligt").unwrap();
        let candidates = CorrectionSearch::new(&lexicon, &index, &query).rank();

        let scores = candidates.iter().map(|candidate| {
            [Tier::Global, Tier::OneWord(30), Tier::TwoWords(1)]
                .map(|tier| Score::new(candidate, tier).half_edits)
        });

        assert!(scores.eq([[2, 0, -1], [3, 1, 0]]));
    }

    #[test]
    fn when_scores_tie_then_count_sound_frequency_and_id_should_break_ties_in_order() {
        let (lexicon, index) = Fixture::new(
            [("bat", 0), ("cat", 0), ("fat", 1), ("mat", 1), ("rat", 2)],
            [],
        )
        .open();
        let a = LookupKey::new("a");
        let words = ["bat", "cat", "fat", "mat", "rat"].map(LookupKey::new);
        let rows = words.iter().map(|word| [&a, word]).zip([2, 1, 1, 1, 1]);
        let bytes = CompletionBuilder::build(&lexicon, rows, []).unwrap();
        let completion = CompletionIndex::open(&lexicon, bytes, None).unwrap();
        let query = Query::parse("a kat").unwrap();
        let mut search = CorrectionSearch::new(&lexicon, &index, &query);
        let completer = Completer::new(&lexicon, &completion, &query);

        let ranking = SuggestionRanking::new(&mut search, &completer);

        let words = ranking
            .capped
            .iter()
            .map(|(score, _)| lexicon.word(score.id).unwrap());
        assert!(words.eq(["bat", "cat", "rat", "fat", "mat"]));
    }

    #[test]
    fn when_rankings_overlap_then_duplicates_should_not_consume_a_turn() {
        let (lexicon, index) =
            Fixture::new([("a", 1), ("b", 1), ("c", 1), ("d", 1), ("e", 1)], []).open();
        let [a, b, c, d, e] =
            ["a", "b", "c", "d", "e"].map(|word| lexicon.id(&LookupKey::new(word)).unwrap());
        let query = Query::parse("x").unwrap();
        let candidates = CorrectionSearch::new(&lexicon, &index, &query).rank();
        let mut selected = vec![Selection::Exact(completion::Candidate {
            id: a,
            tier: Tier::Global,
            frequency: 1,
        })];
        let ranking = SuggestionRanking {
            capped: [1, 3]
                .map(|i| (Score::new(&candidates[i], Tier::Global), i))
                .into(),
            conventional: candidates.len(),
            candidates,
        };

        ranking.refill(&mut selected, 10);

        assert!(selected.iter().map(Selection::id).eq([a, b, c, d, e]));
    }
}
