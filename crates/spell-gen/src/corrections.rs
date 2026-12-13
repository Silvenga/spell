use anyhow::{Context, Result, bail, ensure};
use spell_db::{CorrectionBuilder, Lexicon};
use spell_text::LookupKey;
use std::collections::BTreeSet;
use std::io::BufRead;

pub struct Corrections {
    pairs: BTreeSet<(LookupKey, LookupKey)>,
}

impl Corrections {
    pub fn read(manifest: impl BufRead, lexicon: &Lexicon) -> Result<Self> {
        let pairs = {
            let mut pairs = BTreeSet::new();

            for line in manifest.lines() {
                let row = line.context("Cannot read spelling pair")?;
                let fields: Vec<_> = row.split('\t').collect();
                let [revision, query, target] = fields.as_slice() else {
                    bail!("Expected revision, query, and target in spelling pair: {row}");
                };
                let query = LookupKey::new(query);
                let target = LookupKey::new(target);
                ensure!(
                    !query.as_str().is_empty(),
                    "Empty spelling query at {revision}"
                );
                ensure!(
                    lexicon.contains(&target),
                    "Unknown correction target '{}' at {revision}",
                    target.as_str()
                );
                pairs.insert((query, target));
            }
            pairs
        };
        Ok(Self { pairs })
    }

    pub fn build(self, lexicon: &Lexicon) -> Result<Vec<u8>> {
        let pairs = self.pairs.iter().map(|(query, target)| (query, target));
        Ok(CorrectionBuilder::build(lexicon, pairs)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon;
    use std::io;

    #[test]
    fn when_edits_overlap_then_pairs_should_preserve_distinct_targets_in_order() -> Result<()> {
        let inventory =
            lexicon::Lexicon::read(b"resume\nfield\nfile\n".as_slice(), io::empty())?.build()?;
        let lexicon = Lexicon::open(&inventory, None)?;
        let manifest = "1\tRESUM\tRésumé\n2\tfiel\tfile\n3\trésum\tresume\n4\tFiel\tfield\n";

        let corrections = Corrections::read(manifest.as_bytes(), &lexicon)?;

        let pairs: Vec<_> = corrections.pairs.into_iter().collect();
        assert_eq!(
            pairs,
            [
                (LookupKey::new("fiel"), LookupKey::new("field")),
                (LookupKey::new("fiel"), LookupKey::new("file")),
                (LookupKey::new("resum"), LookupKey::new("resume")),
            ]
        );
        Ok(())
    }

    #[test]
    fn when_target_is_only_in_corpus_then_loading_should_fail() -> Result<()> {
        let inventory =
            lexicon::Lexicon::read(b"field\n".as_slice(), b"1\tfile\n".as_slice())?.build()?;
        let lexicon = Lexicon::open(&inventory, None)?;
        let manifest = "1\tfiel\tfile\n";

        let result = Corrections::read(manifest.as_bytes(), &lexicon);

        assert!(result.is_err());
        Ok(())
    }
}
