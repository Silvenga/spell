use crate::edit_trainer::EditTrainer;
use crate::sources::Sources;
use anyhow::{Context, Result, bail, ensure};
use spell_db::{CorrectionBuilder, EditModel, Lexicon, Source};
use spell_text::{LookupKey, Tokenizer};
use std::collections::BTreeSet;
use std::io::BufRead;
use std::num::NonZeroU64;

pub struct Corrections {
    pairs: BTreeSet<(LookupKey, LookupKey)>,
    revisions: BTreeSet<String>,
}

impl Corrections {
    pub fn read(manifest: impl BufRead, lexicon: &Lexicon) -> Result<Self> {
        let mut pairs = BTreeSet::new();
        let mut revisions = BTreeSet::new();

        for line in manifest.lines() {
            let row = line.context("Cannot read spelling pair")?;
            let fields: Vec<_> = row.split('\t').collect();
            let [revision, query, target] = fields.as_slice() else {
                bail!("Expected revision, query, and target in spelling pair: {row}");
            };
            let query = Tokenizer::new(query)
                .next()
                .filter(|token| token.range() == (0..query.len()))
                .with_context(|| {
                    format!("Expected a single spelling query at {revision}: {query}")
                })?
                .into_key();
            let target = LookupKey::new(target);
            ensure!(query != target, "Identity correction at {revision}: {row}");
            ensure!(
                lexicon.contains(&target),
                "Unknown correction target '{}' at {revision}",
                target.as_str()
            );
            revisions.insert((*revision).to_owned());
            pairs.insert((query, target));
        }
        Ok(Self { pairs, revisions })
    }

    pub fn train(&self, trainer: EditTrainer) -> Result<Option<EditModel>> {
        trainer.train(&self.pairs)
    }

    pub fn build(self, lexicon: &Lexicon, model: Option<&EditModel>) -> Result<Vec<u8>> {
        let pairs = self.pairs.iter().map(|(query, target)| (query, target));
        let mut revisions = Vec::with_capacity(self.revisions.len());
        for revision in self.revisions {
            // Older prepared caches store full diff links instead of revision IDs.
            if revision.starts_with("https://") {
                revisions.push(revision);
            } else {
                let id = revision
                    .parse::<NonZeroU64>()
                    .with_context(|| format!("Invalid Wikipedia revision: {revision}"))?;
                revisions.push(format!(
                    "https://en.wikipedia.org/wiki/Special:PermanentLink/{id}"
                ));
            }
        }
        let mut source = Source {
            name: "English Wikipedia".into(),
            purpose: "Listed corrections".into(),
            version: match revisions.len() {
                1 => "1 revision".into(),
                count => format!("{count} revisions"),
            },
            url: "https://en.wikipedia.org/".into(),
            attribution: "English Wikipedia contributors. Spell filtered, normalized, and merged the spelling pairs.".into(),
            license: "CC BY-SA 4.0".into(),
            license_url: "https://creativecommons.org/licenses/by-sa/4.0/".into(),
            revisions,
        };
        let Some(model) = model else {
            return Ok(CorrectionBuilder::build_with_sources(
                lexicon,
                pairs,
                &[source],
            )?);
        };
        source.purpose = format!("Listed corrections and edit model v{}", EditModel::VERSION);
        source.attribution = "English Wikipedia contributors. Spell filtered, normalized, and merged the spelling pairs and estimated directional edit rates.".into();
        let exposure =
            Sources::leipzig("100K", "Character and character-pair counts for edit rates");
        Ok(CorrectionBuilder::build_with_model(
            lexicon,
            pairs,
            &[source, exposure],
            Some(model),
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon;
    use spell_db::CorrectionIndex;
    use std::io;

    #[test]
    fn when_a_page_lists_alternatives_then_the_index_should_credit_it_once() -> Result<()> {
        let inventory =
            lexicon::Lexicon::read(b"eight\neighth\n".as_slice(), io::empty())?.build()?;
        let lexicon = Lexicon::open(inventory, None)?;
        let manifest = "1197210270\teigth\teight\n1197210270\teigth\teighth\n";

        let corrections = Corrections::read(manifest.as_bytes(), &lexicon)?;
        let model = corrections.train(EditTrainer::new())?;
        let bytes = corrections.build(&lexicon, model.as_ref())?;
        let index = CorrectionIndex::open(&lexicon, bytes, None)?;

        assert_eq!(index.misspelling_targets(&LookupKey::new("eigth")).len(), 2);
        assert!(index.edit_model().is_some());
        assert_eq!(
            index.sources()[0].revisions,
            ["https://en.wikipedia.org/wiki/Special:PermanentLink/1197210270"]
        );
        Ok(())
    }

    #[test]
    fn when_a_pair_is_unreachable_or_unchanged_then_loading_should_fail() -> Result<()> {
        let inventory = lexicon::Lexicon::read(b"resume\n".as_slice(), io::empty())?.build()?;
        let lexicon = Lexicon::open(inventory, None)?;

        for query in ["re-sume", "re sume", "Résumé"] {
            let manifest = format!("1\t{query}\tresume\n");
            assert!(Corrections::read(manifest.as_bytes(), &lexicon).is_err());
        }
        Ok(())
    }

    #[test]
    fn when_revisions_share_a_pair_then_the_index_should_credit_both_edits() -> Result<()> {
        let inventory = lexicon::Lexicon::read(b"field\n".as_slice(), io::empty())?.build()?;
        let lexicon = Lexicon::open(inventory, None)?;
        let manifest = "https://example.org/1\tfiel\tfield\nhttps://example.org/2\tfiel\tfield\n";

        let bytes = Corrections::read(manifest.as_bytes(), &lexicon)?.build(&lexicon, None)?;
        let index = CorrectionIndex::open(&lexicon, bytes, None)?;

        assert_eq!(index.misspelling_pair_count(), 1);
        assert_eq!(
            index.sources()[0].revisions,
            ["https://example.org/1", "https://example.org/2"]
        );
        Ok(())
    }

    #[test]
    fn when_pairs_cannot_train_then_the_index_should_keep_all_listed_corrections() -> Result<()> {
        let inventory = lexicon::Lexicon::read(b"street\n".as_slice(), io::empty())?.build()?;
        let lexicon = Lexicon::open(inventory, None)?;
        for (manifest, count, trained) in [
            ("", 0, false),
            ("1\tstraße\tstreet\n", 1, false),
            ("1\tstraße\tstreet\n2\tstret\tstreet\n", 2, true),
        ] {
            let corrections = Corrections::read(manifest.as_bytes(), &lexicon)?;

            let model = corrections.train(EditTrainer::new())?;
            let bytes = corrections.build(&lexicon, model.as_ref())?;
            let index = CorrectionIndex::open(&lexicon, bytes, None)?;

            assert_eq!(index.misspelling_pair_count(), count);
            assert_eq!(index.edit_model().is_some(), trained);
            assert_eq!(index.sources().len(), 1 + usize::from(trained));
        }
        Ok(())
    }

    #[test]
    fn when_edits_overlap_then_pairs_should_preserve_distinct_targets_in_order() -> Result<()> {
        let inventory =
            lexicon::Lexicon::read(b"resume\nfield\nfile\n".as_slice(), io::empty())?.build()?;
        let lexicon = Lexicon::open(inventory, None)?;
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
        let lexicon = Lexicon::open(inventory, None)?;
        let manifest = "1\tfiel\tfile\n";

        let result = Corrections::read(manifest.as_bytes(), &lexicon);

        assert!(result.is_err());
        Ok(())
    }
}
