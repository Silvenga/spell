use crate::completion::Candidate;

pub struct Ranking {
    limit: usize,
    ranked: Vec<Candidate>,
}

impl Ranking {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            ranked: Vec::new(),
        }
    }

    pub fn is_full(&self) -> bool {
        self.ranked.len() == self.limit
    }

    pub fn fill(&mut self, candidates: impl IntoIterator<Item = Candidate>) {
        // Each bucket contains unique IDs. Only earlier, stronger tiers can overlap.
        let previous = self.ranked.len();
        for candidate in candidates {
            let position = self
                .ranked
                .partition_point(|other| other.rank() < candidate.rank());
            if position < self.limit
                && !self.ranked[..previous]
                    .iter()
                    .any(|other| other.id == candidate.id)
            {
                self.ranked.insert(position, candidate);
                self.ranked.truncate(self.limit);
            }
        }
    }

    pub fn into_ranked(self) -> Vec<Candidate> {
        self.ranked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::completion::Tier;
    use spell_db::{Lexicon, LexiconBuilder};
    use spell_text::LookupKey;

    #[test]
    fn when_candidates_arrive_out_of_order_then_ranking_should_keep_the_best_matches() {
        let keys = ["a", "b", "c", "d", "e", "f"].map(LookupKey::new);
        let bytes = LexiconBuilder::build(keys.iter().map(|key| (key, 0))).unwrap();
        let lexicon = Lexicon::open(&bytes, None).unwrap();
        let candidate = |key, tier, frequency| Candidate {
            id: lexicon.id(key).unwrap(),
            tier,
            frequency,
        };
        let a = candidate(&keys[0], Tier::OneWord(1), 100);
        let b = candidate(&keys[1], Tier::OneWord(2), 1);
        let c = candidate(&keys[2], Tier::OneWord(2), 1);
        let d = candidate(&keys[3], Tier::OneWord(2), 2);
        let e = candidate(&keys[4], Tier::TwoWords(1), 0);
        let f = candidate(&keys[5], Tier::Global, 500);
        let expected = [e, d, b, c, a, f];

        for limit in 0..=expected.len() {
            let mut ranking = Ranking::new(limit);
            ranking.fill([f, a, c, b, e, d]);

            assert_eq!(ranking.into_ranked(), expected[..limit]);
        }
    }
}
