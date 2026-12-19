use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use spell_db::EditModel;
use spell_text::LookupKey;
use std::collections::BTreeSet;

const WIDTH: usize = EditModel::WIDTH;

pub struct EditTrainer {
    unigrams: [u64; WIDTH],
    bigrams: [u64; EditModel::MATRIX],
    counts: Vec<f64>,
}

impl EditTrainer {
    pub fn new() -> Self {
        Self {
            unigrams: [0; WIDTH],
            bigrams: [0; EditModel::MATRIX],
            counts: vec![0.0; EditModel::CELLS],
        }
    }

    pub fn observe(&mut self, word: &LookupKey) {
        let bytes = word.as_str().as_bytes();
        if !bytes.iter().all(|&byte| EditModel::symbol(byte).is_some()) {
            return;
        }
        let mut previous = EditModel::START;
        self.unigrams[previous] += 1;
        for &byte in bytes {
            let symbol = EditModel::symbol(byte).expect("checked alphabet");
            self.unigrams[symbol] += 1;
            self.bigrams[previous * WIDTH + symbol] += 1;
            previous = symbol;
        }
    }

    pub fn train(mut self, pairs: &BTreeSet<(LookupKey, LookupKey)>) -> Result<Option<EditModel>> {
        // Refit both partitions in the frozen experiment's order. Changing the
        // addition order of fractional path counts changes the model bytes.
        let mut ordered: Vec<_> = pairs.iter().collect();
        ordered.sort_by_cached_key(|(query, _)| Sha256::digest(query.as_str())[0] < 51);
        for (query, target) in ordered {
            self.align(target.as_str(), query.as_str())
                .with_context(|| {
                    format!("Cannot align {} to {}", target.as_str(), query.as_str())
                })?;
        }

        let total: f64 = self.counts.iter().sum();
        if total == 0.0 {
            return Ok(None);
        }
        let cells = (0..EditModel::CELLS)
            .filter(|&i| EditModel::supported(i))
            .count();
        let alpha = 0.1;
        for (i, count) in self.counts.iter_mut().enumerate() {
            if !EditModel::supported(i) {
                continue;
            }
            let pair = i % EditModel::MATRIX;
            let exposure =
                if i < EditModel::DELETE || (EditModel::SUBSTITUTE..EditModel::SWAP).contains(&i) {
                    self.unigrams[pair / WIDTH]
                } else {
                    self.bigrams[pair]
                };
            *count = (*count + alpha) * total
                / (total + alpha * cells as f64)
                / (exposure as f64 + 100.0);
        }
        Ok(Some(EditModel::from_rates(self.counts)?))
    }

    fn align(&mut self, intended: &str, typed: &str) -> Result<()> {
        let encode = |word: &str| {
            word.bytes()
                .map(EditModel::symbol)
                .collect::<Option<Vec<_>>>()
        };
        // Keep mappings outside the model alphabet in the exact lookup only.
        let (Some(word), Some(query)) = (encode(intended), encode(typed)) else {
            return Ok(());
        };
        let width = query.len() + 1;
        let size = width
            .checked_mul(word.len() + 1)
            .context("Alignment overflow")?;
        ensure!(size <= 1_000_000, "Oversized correction alignment");
        let mut grid = Vec::with_capacity(size);
        grid.push(Alignment {
            distance: 0,
            paths: 1,
            predecessors: Vec::new(),
        });
        for i in 0..=word.len() {
            let previous = if i < 2 { EditModel::START } else { word[i - 2] };
            let current = if i == 0 {
                EditModel::START
            } else {
                word[i - 1]
            };
            for j in 0..=query.len() {
                let index = i * width + j;
                if index == 0 {
                    continue;
                }
                let mut best = Alignment {
                    distance: usize::MAX,
                    paths: 0,
                    predecessors: Vec::new(),
                };
                let mut consider = |from: usize, edit: Option<usize>| {
                    let distance = grid[from].distance + usize::from(edit.is_some());
                    if distance < best.distance {
                        best.distance = distance;
                        best.paths = 0;
                        best.predecessors.clear();
                    }
                    if distance == best.distance {
                        best.paths = best.paths.saturating_add(grid[from].paths);
                        best.predecessors.push((from, edit));
                    }
                };
                if i > 0 {
                    consider(
                        index - width,
                        Some(EditModel::DELETE + previous * WIDTH + current),
                    );
                }
                if j > 0 {
                    let symbol = query[j - 1];
                    consider(
                        index - 1,
                        Some(EditModel::INSERT + current * WIDTH + symbol),
                    );
                    if i > 0 {
                        let substitution = (current != symbol)
                            .then_some(EditModel::SUBSTITUTE + current * WIDTH + symbol);
                        consider(index - width - 1, substitution);
                    }
                    if i >= 2
                        && j >= 2
                        && current != previous
                        && previous == symbol
                        && current == query[j - 2]
                    {
                        consider(
                            index - 2 * width - 2,
                            Some(EditModel::SWAP + previous * WIDTH + current),
                        );
                    }
                }
                grid.push(best);
            }
        }

        let paths = grid[size - 1].paths;
        // Bound the backtracking work even for pathological runs of repeated letters.
        ensure!(
            paths.saturating_mul(word.len() + query.len()) <= 1_000_000,
            "Too many minimum correction alignments"
        );
        let weight = 1.0 / paths as f64;
        let mut pending = vec![size - 1];
        while let Some(index) = pending.pop() {
            for &(from, edit) in &grid[index].predecessors {
                if let Some(event) = edit {
                    // Each incoming path contains this edit. Repeated addition
                    // preserves the rounding of the frozen per-path counts.
                    for _ in 0..grid[from].paths {
                        self.counts[event] += weight;
                    }
                }
                pending.push(from);
            }
        }
        Ok(())
    }
}

struct Alignment {
    distance: usize,
    paths: usize,
    predecessors: Vec<(usize, Option<usize>)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_edits_overlap_then_each_minimum_path_should_share_one_pair() -> Result<()> {
        let mut trainer = EditTrainer::new();

        trainer.align("ab", "abb")?;
        trainer.align("aab", "ab")?;
        trainer.align("abc", "bacd")?;

        assert_eq!(
            trainer.counts[EditModel::DELETE + EditModel::START * WIDTH],
            0.5
        );
        assert_eq!(trainer.counts[EditModel::DELETE], 0.5);
        assert_eq!(trainer.counts[EditModel::INSERT + 1], 0.5);
        assert_eq!(trainer.counts[EditModel::INSERT + WIDTH + 1], 0.5);
        assert_eq!(trainer.counts[EditModel::SWAP + 1], 1.0);
        assert_eq!(trainer.counts[EditModel::INSERT + 2 * WIDTH + 3], 1.0);
        assert_eq!(trainer.counts.iter().sum::<f64>(), 4.0);
        Ok(())
    }

    #[test]
    fn when_the_query_differs_then_training_should_follow_the_intended_direction() -> Result<()> {
        let mut trainer = EditTrainer::new();

        trainer.align("a", "ba")?;
        trainer.align("ab", "a")?;
        trainer.align("ab", "ac")?;
        trainer.align("ab", "ba")?;

        let mut expected = vec![0.0; EditModel::CELLS];
        expected[EditModel::START * WIDTH + 1] = 1.0;
        expected[EditModel::DELETE + 1] = 1.0;
        expected[EditModel::SUBSTITUTE + WIDTH + 2] = 1.0;
        expected[EditModel::SWAP + 1] = 1.0;
        assert_eq!(trainer.counts, expected);
        Ok(())
    }
}
