use crate::sources::Sources;
use anyhow::{Context, Result};
use indexmap::IndexMap;
use spell_db::{CompletionBuilder, Lexicon, Source};
use spell_text::LookupKey;
use std::collections::HashMap;
use std::io::BufRead;

pub struct Completions {
    tokens: IndexMap<LookupKey, bool>,
    bigrams: HashMap<[usize; 2], u32>,
    trigrams: HashMap<[usize; 3], u32>,
}

impl Completions {
    pub fn read(sentences: impl BufRead, lexicon: &Lexicon) -> Result<Self> {
        let mut tokens = IndexMap::new();
        let mut bigrams = HashMap::new();
        let mut trigrams = HashMap::new();

        for line in sentences.lines() {
            let row = line.context("Cannot read Leipzig sentence")?;
            let mut older = None;
            let mut latest = None;

            for token in Sources::sentence_tokens(&row)? {
                if !token.continues_phrase() {
                    older = None;
                    latest = None;
                }

                let entry = tokens.entry(token.into_key());
                let target = entry.index();
                let in_inventory = *entry.or_insert_with_key(|key| lexicon.contains(key));
                if let Some(previous) = latest
                    && in_inventory
                {
                    let bigram = [previous, target];
                    Self::increment(bigrams.entry(bigram).or_default())?;

                    if let Some(first) = older {
                        let trigram = [first, previous, target];
                        Self::increment(trigrams.entry(trigram).or_default())?;
                    }
                }

                older = latest;
                latest = Some(target);
            }
        }
        Ok(Self {
            tokens,
            bigrams,
            trigrams,
        })
    }

    pub fn build(self, lexicon: &Lexicon) -> Result<Vec<u8>> {
        let keys = self.tokens.keys();
        let resolve = |id: usize| &keys[id];
        let bigrams = self
            .bigrams
            .into_iter()
            .map(|(ids, count)| (ids.map(resolve), count));
        let trigrams = self
            .trigrams
            .into_iter()
            .map(|(ids, count)| (ids.map(resolve), count));
        Ok(CompletionBuilder::build_with_sources(
            lexicon,
            bigrams,
            trigrams,
            &[Self::source()],
        )?)
    }

    fn source() -> Source {
        Sources::leipzig("300K", "Two- and three-word phrase counts")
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
    use crate::lexicon;
    use spell_db::CompletionIndex;
    use std::io;

    #[test]
    fn when_phrases_overlap_then_counts_should_include_each_eligible_suffix() -> Result<()> {
        let inventory =
            lexicon::Lexicon::read(b"cat\nruns\nfast\n".as_slice(), io::empty())?.build()?;
        let lexicon = Lexicon::open(inventory, None)?;
        let sentences = "1\tA cat runs fast\n2\tCat runs\n";
        let [a, cat, runs, fast] = ["a", "cat", "runs", "fast"].map(LookupKey::new);
        let expected = CompletionBuilder::build_with_sources(
            &lexicon,
            [([&a, &cat], 1), ([&cat, &runs], 2), ([&runs, &fast], 1)],
            [([&a, &cat, &runs], 1), ([&cat, &runs, &fast], 1)],
            &[Completions::source()],
        )?;

        let completions = Completions::read(sentences.as_bytes(), &lexicon)?;

        assert_eq!(completions.tokens.len(), 4);
        assert_eq!(completions.build(&lexicon)?, expected);
        Ok(())
    }

    #[test]
    fn when_anchors_are_outside_inventory_then_counts_should_keep_them_as_context() -> Result<()> {
        let inventory = lexicon::Lexicon::read(b"flight\n".as_slice(), io::empty())?.build()?;
        let lexicon = Lexicon::open(inventory, None)?;
        let sentences = "1\tTime of flight\n2\ttime OF FLIGHT\n3\tof flight\n";
        let [time, of, flight] = ["time", "of", "flight"].map(LookupKey::new);
        let target = lexicon.id(&flight).unwrap();

        let bytes = Completions::read(sentences.as_bytes(), &lexicon)?.build(&lexicon)?;
        let index = CompletionIndex::open(&lexicon, bytes, None)?;

        assert_eq!(index.bucket(None, &of).unwrap().count(target), Some(3));
        assert_eq!(
            index.bucket(Some(&time), &of).unwrap().count(target),
            Some(2)
        );
        Ok(())
    }

    #[test]
    fn when_phrases_break_then_counts_should_exclude_cross_boundary_words() -> Result<()> {
        let inventory = lexicon::Lexicon::read(b"flight\n".as_slice(), io::empty())?.build()?;
        let lexicon = Lexicon::open(inventory, None)?;
        let sentences =
            "1\ttime of\n2\tflight\n3\ttime of, flight\n4\ttime of 2 flight\n5\ttime, of flight\n";
        let [of, flight] = ["of", "flight"].map(LookupKey::new);
        let expected = CompletionBuilder::build_with_sources(
            &lexicon,
            [([&of, &flight], 1)],
            [],
            &[Completions::source()],
        )?;

        let bytes = Completions::read(sentences.as_bytes(), &lexicon)?.build(&lexicon)?;

        assert_eq!(bytes, expected);
        Ok(())
    }

    #[test]
    fn when_a_count_reaches_u32_max_then_increment_should_report_overflow() {
        let mut count = u32::MAX;

        let error = Completions::increment(&mut count).unwrap_err();

        assert_eq!(error.to_string(), "Continuation count exceeds u32");
        assert_eq!(count, u32::MAX);
    }
}
