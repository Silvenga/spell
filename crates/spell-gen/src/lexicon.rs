use crate::edit_trainer::EditTrainer;
use crate::sources::Sources;
use anyhow::{Context, Result, ensure};
use spell_db::{LexiconBuilder, Source};
use spell_text::LookupKey;
use std::collections::BTreeMap;
use std::io::BufRead;

pub struct Lexicon {
    counts: BTreeMap<LookupKey, u32>,
    trainer: EditTrainer,
}

impl Lexicon {
    pub fn read(inventory: impl BufRead, sentences: impl BufRead) -> Result<Self> {
        let mut trainer = EditTrainer::new();
        let counts = {
            let mut counts = BTreeMap::new();

            for line in inventory.lines() {
                let key = LookupKey::new(&line.context("Cannot read ESDB entry")?);
                ensure!(!key.as_str().is_empty(), "Empty ESDB lookup key");
                counts.insert(key, 0u32);
            }

            for line in sentences.lines() {
                let row = line.context("Cannot read Leipzig sentence")?;
                for token in Sources::sentence_tokens(&row)? {
                    trainer.observe(token.key());
                    if let Some(count) = counts.get_mut(token.key()) {
                        *count = count.checked_add(1).context("Unigram count exceeds u32")?;
                    }
                }
            }
            counts
        };
        Ok(Self { counts, trainer })
    }

    pub fn into_trainer(self) -> EditTrainer {
        self.trainer
    }

    pub fn build(&self) -> Result<Vec<u8>> {
        let entries = self.counts.iter().map(|(key, count)| (key, *count));
        let inventory = Source {
            name: "English Speller Database (ESDB)".into(),
            purpose: "Word list".into(),
            version: "2026.02.25, US English, size 60".into(),
            url: "https://downloads.sourceforge.net/project/wordlist/speller/2026.02.25/wordlist-en_US-2026.02.25.zip".into(),
            attribution: "Copyright 2000-2026 by Kevin Atkinson. See README_en_US.txt for full credits.".into(),
            license: "Permission notice".into(),
            license_url: "https://github.com/en-wl/wordlist-diff/blob/71d7dd07676edb60ade43552e10b41314b7e9287/Copyright".into(),
            revisions: Vec::new(),
        };
        let frequencies = Sources::leipzig("100K", "Word frequencies");
        Ok(LexiconBuilder::build_with_sources(
            entries,
            "en",
            &[inventory, frequencies],
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_spellings_normalize_together_then_counts_should_share_one_sorted_entry() -> Result<()> {
        let inventory = "Résumé\r\nDon't\r\nresume\r\n";
        let sentences = "1\tRésumé, RESUME!\n2\tDon't forget your re\u{301}sume\u{301}.\n";

        let lexicon = Lexicon::read(inventory.as_bytes(), sentences.as_bytes())?;

        let entries: Vec<_> = lexicon.counts.into_iter().collect();
        assert_eq!(
            entries,
            [(LookupKey::new("don't"), 1), (LookupKey::new("resume"), 3)]
        );
        Ok(())
    }

    #[test]
    fn when_corpus_and_inventory_differ_then_membership_should_follow_inventory() -> Result<()> {
        let inventory = "color\nflight\n";
        let sentences = "1\tColour in flight.\n";

        let bytes = Lexicon::read(inventory.as_bytes(), sentences.as_bytes())?.build()?;
        let lexicon = spell_db::Lexicon::open(bytes, None)?;

        let color = lexicon.id(&LookupKey::new("color")).unwrap();
        let flight = lexicon.id(&LookupKey::new("flight")).unwrap();
        assert_eq!(lexicon.frequency(color), Some(0));
        assert_eq!(lexicon.frequency(flight), Some(1));
        assert!(!lexicon.contains(&LookupKey::new("colour")));
        Ok(())
    }
}
