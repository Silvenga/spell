use crate::lexicon::Lexicon;
use crate::sources::Sources;
use anyhow::{Context, Result};
use spell_text::LookupKey;
use std::collections::BTreeMap;
use std::io::BufRead;

#[cfg_attr(not(test), expect(dead_code, reason = "Pending completion builder"))]
pub struct Completions {
    bigrams: BTreeMap<[LookupKey; 2], u32>,
    trigrams: BTreeMap<[LookupKey; 3], u32>,
}

impl Completions {
    pub fn read(sentences: impl BufRead, lexicon: &Lexicon) -> Result<Self> {
        let mut bigrams = BTreeMap::new();
        let mut trigrams = BTreeMap::new();

        for line in sentences.lines() {
            let row = line.context("Cannot read Leipzig sentence")?;
            let mut older = None;
            let mut latest: Option<LookupKey> = None;

            for token in Sources::sentence_tokens(&row)? {
                if !token.continues_phrase() {
                    older = None;
                    latest = None;
                }

                let target = token.into_key();
                if let Some(previous) = &latest
                    && lexicon.contains(&target)
                {
                    let bigram = [previous.clone(), target.clone()];
                    Self::increment(bigrams.entry(bigram).or_default())?;

                    if let Some(first) = older {
                        let trigram = [first, previous.clone(), target.clone()];
                        Self::increment(trigrams.entry(trigram).or_default())?;
                    }
                }

                older = latest;
                latest = Some(target);
            }
        }
        Ok(Self { bigrams, trigrams })
    }

    fn increment(count: &mut u32) -> Result<()> {
        *count = count
            .checked_add(1)
            .context("Continuation count exceeds u32")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn when_phrases_overlap_then_counts_should_include_each_eligible_suffix() -> Result<()> {
        let lexicon = Lexicon::read("cat\nruns\nfast\n".as_bytes(), io::empty())?;
        let sentences = "1\tA cat runs fast\n2\tCat runs\n";

        let completions = Completions::read(sentences.as_bytes(), &lexicon)?;

        assert_eq!(
            completions.bigrams,
            BTreeMap::from([
                (["a", "cat"].map(LookupKey::new), 1),
                (["cat", "runs"].map(LookupKey::new), 2),
                (["runs", "fast"].map(LookupKey::new), 1),
            ])
        );
        assert_eq!(
            completions.trigrams,
            BTreeMap::from([
                (["a", "cat", "runs"].map(LookupKey::new), 1),
                (["cat", "runs", "fast"].map(LookupKey::new), 1),
            ])
        );
        Ok(())
    }

    #[test]
    fn when_anchors_are_outside_inventory_then_counts_should_keep_them_as_context() -> Result<()> {
        let lexicon = Lexicon::read("flight\n".as_bytes(), io::empty())?;
        let sentences = "1\tTime of flight\n2\ttime OF FLIGHT\n";

        let completions = Completions::read(sentences.as_bytes(), &lexicon)?;

        assert_eq!(
            completions.bigrams,
            BTreeMap::from([(["of", "flight"].map(LookupKey::new), 2)])
        );
        assert_eq!(
            completions.trigrams,
            BTreeMap::from([(["time", "of", "flight"].map(LookupKey::new), 2)])
        );
        Ok(())
    }

    #[test]
    fn when_phrases_break_then_counts_should_exclude_cross_boundary_words() -> Result<()> {
        let lexicon = Lexicon::read("flight\n".as_bytes(), io::empty())?;
        let sentences =
            "1\ttime of\n2\tflight\n3\ttime of, flight\n4\ttime of 2 flight\n5\ttime, of flight\n";

        let completions = Completions::read(sentences.as_bytes(), &lexicon)?;

        assert_eq!(
            completions.bigrams,
            BTreeMap::from([(["of", "flight"].map(LookupKey::new), 1)])
        );
        assert!(completions.trigrams.is_empty());
        Ok(())
    }
}
