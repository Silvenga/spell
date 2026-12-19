use crate::completion::Tier;
use spell_db::EditModel;
use std::array;
use std::cmp::Ordering;

const WIDTH: usize = EditModel::WIDTH;

pub struct Channel<'a> {
    rates: &'a [f64],
    query: Vec<usize>,
    rows: [Vec<Path>; 3],
}

impl<'a> Channel<'a> {
    pub fn new(model: &'a EditModel, query: &str) -> Option<Self> {
        let query = query
            .bytes()
            .map(EditModel::symbol)
            .collect::<Option<Vec<_>>>()?;
        let rows = array::from_fn(|_| vec![Path::START; query.len() + 1]);
        Some(Self {
            rates: model.rates(),
            query,
            rows,
        })
    }

    // Retrieval already rejected distant postings. Only score surviving words,
    // summing the mass of every minimum-distance OSA alignment.
    pub fn score(&mut self, word: &str, frequency: u32) -> Option<ChannelScore> {
        self.rows[1][0] = Path::START;
        for (j, &typed) in self.query.iter().enumerate() {
            let rate = self.rates[EditModel::INSERT + EditModel::START * WIDTH + typed];
            self.rows[1][j + 1] = self.rows[1][j].edit(rate);
        }
        let mut prefix = 0.0_f64;
        let mut previous = EditModel::START;
        for (i, byte) in word.bytes().enumerate() {
            let symbol = EditModel::symbol(byte)?;
            let deletion = self.rates[EditModel::DELETE + previous * WIDTH + symbol];
            let [older, last, current] = &mut self.rows;
            current[0] = last[0].edit(deletion);
            for (j, &typed) in self.query.iter().enumerate() {
                let mut best = if symbol == typed {
                    last[j]
                } else {
                    last[j].edit(self.rates[EditModel::SUBSTITUTE + symbol * WIDTH + typed])
                };
                best.merge(last[j + 1].edit(deletion));
                best.merge(current[j].edit(self.rates[EditModel::INSERT + symbol * WIDTH + typed]));
                // START cannot match a typed symbol, so the first row never
                // reads the previous candidate's scratch data from `older`.
                if j > 0 && previous == typed && symbol == self.query[j - 1] && previous != symbol {
                    best.merge(
                        older[j - 1].edit(self.rates[EditModel::SWAP + previous * WIDTH + symbol]),
                    );
                }
                current[j + 1] = best;
            }
            if i + 1 < word.len() {
                prefix = prefix.max(current[self.query.len()].mass);
            }
            previous = symbol;
            self.rows.rotate_left(1);
        }
        let prior = (f64::from(frequency) + 0.5).ln();
        let whole = prior + self.rows[1][self.query.len()].mass.ln();
        let partial = prior + prefix.ln() - ChannelScore::PREFIX_COST;
        whole.is_finite().then_some(ChannelScore {
            prior,
            whole,
            partial: partial.is_finite().then_some(partial),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelScore {
    pub prior: f64,
    pub whole: f64,
    pub partial: Option<f64>,
}

impl ChannelScore {
    pub const PREFIX_COST: f64 = 4.5;

    pub fn bonus(tier: Tier) -> f64 {
        match tier {
            Tier::TwoWords(_) => 13.5,
            Tier::OneWord(_) => 9.0,
            Tier::Global => 0.0,
        }
    }

    pub fn contextual(self, tier: Tier) -> f64 {
        self.whole.max(self.partial.unwrap_or(self.whole)) + Self::bonus(tier)
    }
}

#[derive(Clone, Copy)]
struct Path {
    edits: usize,
    mass: f64,
}

impl Path {
    const START: Self = Self {
        edits: 0,
        mass: 1.0,
    };

    fn edit(self, rate: f64) -> Self {
        Self {
            edits: self.edits + 1,
            mass: self.mass * rate,
        }
    }

    fn merge(&mut self, other: Self) {
        match other.edits.cmp(&self.edits) {
            Ordering::Less => *self = other,
            Ordering::Equal => self.mass += other.mass,
            Ordering::Greater => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_multiple_paths_match_then_scoring_should_sum_only_minimum_distance_paths() {
        let mut rates: Vec<_> = (0..EditModel::CELLS)
            .map(|i| if EditModel::supported(i) { 0.01 } else { 0.0 })
            .collect();
        rates[EditModel::INSERT + WIDTH + 1] = 0.05;
        let model = EditModel::from_rates(rates).unwrap();
        let mut channel = Channel::new(&model, "abb").unwrap();

        let repeated = channel.score("ab", 0).unwrap();
        let partial = channel.score("abbot", 0).unwrap();

        assert!((repeated.whole - (0.5_f64 * 0.06).ln()).abs() < 1e-12);
        assert_eq!(partial.partial, Some(0.5_f64.ln() - 4.5));
        assert!(channel.score("ø", 1).is_none());
        assert_eq!(channel.score("ab", 0), Some(repeated));
    }
}
