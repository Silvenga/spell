use crate::corrections::{
    CorrectionSections, EditIndexBuilder, EditModel, MisspellingIndexBuilder, PhoneticIndexBuilder,
};
use crate::{BuildError, Lexicon, Source};
use spell_text::LookupKey;

pub struct CorrectionBuilder;

impl CorrectionBuilder {
    /// Accepts unordered (misspelling, target) pairs. Each target must belong to the lexicon.
    pub fn build<'a>(
        lexicon: &Lexicon,
        pairs: impl IntoIterator<Item = (&'a LookupKey, &'a LookupKey)>,
    ) -> Result<Vec<u8>, BuildError> {
        Self::build_with_sources(lexicon, pairs, &[])
    }

    pub fn build_with_sources<'a>(
        lexicon: &Lexicon,
        pairs: impl IntoIterator<Item = (&'a LookupKey, &'a LookupKey)>,
        sources: &[Source],
    ) -> Result<Vec<u8>, BuildError> {
        Self::build_with_model(lexicon, pairs, sources, None)
    }

    pub fn build_with_model<'a>(
        lexicon: &Lexicon,
        pairs: impl IntoIterator<Item = (&'a LookupKey, &'a LookupKey)>,
        sources: &[Source],
        model: Option<&EditModel>,
    ) -> Result<Vec<u8>, BuildError> {
        let edits = EditIndexBuilder::build(lexicon)?;
        let phonetics = PhoneticIndexBuilder::build(lexicon)?;
        let misspellings = MisspellingIndexBuilder::build(lexicon, pairs)?;
        let sections = CorrectionSections {
            edit_directory: edits.directory(),
            edit_postings: edits.postings(),
            phonetic_codes: phonetics.forward(),
            phonetic_directory: phonetics.directory(),
            phonetic_postings: phonetics.postings(),
            misspelling_queries: misspellings.queries().blob(),
            misspelling_offsets: misspellings.queries().offsets(),
            target_starts: misspellings.starts(),
            target_ids: misspellings.targets(),
        };
        Ok(sections.write(lexicon.frame(), sources, model)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::Fixtures;
    use crate::{CorrectionError, CorrectionIndex, EditSearch, LexiconBuilder, PhoneticCodes};

    #[test]
    fn when_a_model_is_present_then_open_should_require_valid_version_dimensions_and_rates() {
        let lexicon = Lexicon::open(Fixtures::lexicon(), None).unwrap();
        let rates = (0..EditModel::CELLS)
            .map(|i| if EditModel::supported(i) { 0.01 } else { 0.0 })
            .collect();
        let model = EditModel::from_rates(rates).unwrap();
        let legacy = CorrectionBuilder::build(&lexicon, []).unwrap();
        let bytes = CorrectionBuilder::build_with_model(&lexicon, [], &[], Some(&model)).unwrap();

        let old = CorrectionIndex::open(&lexicon, legacy, None).unwrap();
        let new = CorrectionIndex::open(&lexicon, bytes.clone(), None).unwrap();

        assert!(old.edit_model().is_none());
        assert_eq!(new.edit_model().unwrap().rates(), model.rates());
        let packed = Fixtures::decode(&bytes);
        let model_len = model.encode().len();
        let start = packed.len() - model_len;
        for (offset, value) in [
            (0, 0.0),
            (0, 1.0),
            (0, -1.0),
            (0, f64::NAN),
            (0, f64::INFINITY),
            (EditModel::START, 0.5),
            (EditModel::SWAP, 0.5),
        ] {
            let mut invalid = packed.clone();
            let cell = start + 4 + offset * 8;
            invalid[cell..cell + 8].copy_from_slice(&value.to_le_bytes());
            assert_eq!(
                CorrectionIndex::open(&lexicon, Fixtures::encode(&invalid), None).unwrap_err(),
                CorrectionError::InvalidEditModel
            );
        }
        let mut invalid = packed.clone();
        invalid[start] += 1;
        assert_eq!(
            CorrectionIndex::open(&lexicon, Fixtures::encode(&invalid), None).unwrap_err(),
            CorrectionError::InvalidEditModel
        );
        for size in [0, 4, model_len - 1] {
            let mut invalid = packed[..start + size].to_vec();
            invalid[16..20].copy_from_slice(&((start + size) as u32).to_le_bytes());
            invalid[216..220].copy_from_slice(&(size as u32).to_le_bytes());
            assert_eq!(
                CorrectionIndex::open(&lexicon, Fixtures::encode(&invalid), None).unwrap_err(),
                CorrectionError::InvalidEditModel
            );
        }
    }

    #[test]
    fn when_pairs_are_reordered_then_the_same_artifact_should_supply_all_three_sources() {
        let [query, field, file] = ["fiel", "field", "file"].map(LookupKey::new);
        let inventory = LexiconBuilder::build([(&file, 0), (&field, 2)]).unwrap();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let pairs = [(&query, &file), (&query, &field)];
        let field_id = lexicon.id(&field).unwrap();
        let file_id = lexicon.id(&file).unwrap();

        let bytes = CorrectionBuilder::build(&lexicon, pairs).unwrap();
        let reordered = CorrectionBuilder::build(&lexicon, pairs.into_iter().rev()).unwrap();
        assert_eq!(bytes, reordered);
        let index = CorrectionIndex::open(&lexicon, bytes, None).unwrap();
        let mut edits = index.edit_postings(&query, EditSearch::Correction);
        let codes = PhoneticCodes::for_query(&query);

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
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let target_id = lexicon.id(&target).unwrap();
        let bytes = CorrectionBuilder::build(&lexicon, []).unwrap();
        let index = CorrectionIndex::open(&lexicon, bytes, None).unwrap();

        let ordinary = index.edit_postings(&query, EditSearch::FuzzyPrefix);
        let mut widened = index.edit_postings(&query, EditSearch::WidenedFuzzyPrefix);

        assert_eq!(ordinary.count(), 0);
        assert!(widened.any(|id| id == target_id));
    }
}
