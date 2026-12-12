use crate::corrections::{EditIndexBuilder, MisspellingIndexBuilder, PhoneticIndexBuilder};
use crate::framing::Writer;
use crate::{BuildError, Lexicon};
use spell_text::LookupKey;

pub struct CorrectionBuilder;

impl CorrectionBuilder {
    /// Accepts unordered (misspelling, target) pairs. Each target must belong to the lexicon.
    pub fn build<'a>(
        lexicon: &Lexicon,
        pairs: impl IntoIterator<Item = (&'a LookupKey, &'a LookupKey)>,
    ) -> Result<Vec<u8>, BuildError> {
        let edits = EditIndexBuilder::build(lexicon)?;
        let phonetics = PhoneticIndexBuilder::build(lexicon)?;
        let misspellings = MisspellingIndexBuilder::build(lexicon, pairs)?;
        Ok(Writer::correction(
            lexicon.frame(),
            &[
                edits.directory(),
                edits.postings(),
                phonetics.forward(),
                phonetics.directory(),
                phonetics.postings(),
                misspellings.queries().blob(),
                misspellings.queries().offsets(),
                misspellings.starts(),
                misspellings.targets(),
            ],
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CorrectionIndex, EditSearch, LexiconBuilder, PhoneticCodes};

    #[test]
    fn when_pairs_are_reordered_then_the_same_artifact_should_supply_all_three_sources() {
        let [query, field, file] = ["fiel", "field", "file"].map(LookupKey::new);
        let inventory = LexiconBuilder::build([(&file, 0), (&field, 2)]).unwrap();
        let lexicon = Lexicon::open(&inventory, None).unwrap();
        let pairs = [(&query, &file), (&query, &field)];
        let field_id = lexicon.id(&field).unwrap();
        let file_id = lexicon.id(&file).unwrap();

        let bytes = CorrectionBuilder::build(&lexicon, pairs).unwrap();
        let reordered = CorrectionBuilder::build(&lexicon, pairs.into_iter().rev()).unwrap();
        let index = CorrectionIndex::open(&lexicon, &bytes, None).unwrap();
        let mut edits = index.edit_postings(&query, EditSearch::Correction);
        let codes = PhoneticCodes::for_query(&query);

        assert_eq!(bytes, reordered);
        assert!(edits.any(|id| id == field_id));
        assert!(index.phonetic_postings(codes).eq([file_id]));
        assert!(codes.shares_sound(index.phonetic_codes(file_id).unwrap()));
        assert!(index.misspelling_targets(&query).eq([field_id, file_id]));
    }

    #[test]
    fn when_a_fuzzy_prefix_needs_three_edits_then_widening_should_recover_the_target() {
        let query = LookupKey::new("heighar");
        let target = LookupKey::new("hierarchy");
        let inventory = LexiconBuilder::build([(&target, 0)]).unwrap();
        let lexicon = Lexicon::open(&inventory, None).unwrap();
        let target_id = lexicon.id(&target).unwrap();
        let bytes = CorrectionBuilder::build(&lexicon, []).unwrap();
        let index = CorrectionIndex::open(&lexicon, &bytes, None).unwrap();

        let ordinary = index.edit_postings(&query, EditSearch::FuzzyPrefix);
        let mut widened = index.edit_postings(&query, EditSearch::WidenedFuzzyPrefix);

        assert_eq!(ordinary.count(), 0);
        assert!(widened.any(|id| id == target_id));
    }
}
