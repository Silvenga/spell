use crate::corrections::{
    CorrectionError, EditIndex, EditModel, EditSearch, MisspellingIndex, PhoneticCodes,
    PhoneticIndex,
};
use crate::framing::Sections;
use crate::{LexicalId, Lexicon, Sha256Digest, Source};
use spell_text::LookupKey;

#[derive(Debug)]
pub struct CorrectionIndex {
    sections: Sections,
    model: Option<EditModel>,
}

impl CorrectionIndex {
    pub fn open(
        lexicon: &Lexicon,
        bytes: Vec<u8>,
        expected: Option<Sha256Digest>,
    ) -> Result<Self, CorrectionError> {
        let sections = lexicon.frame().open_correction(bytes, expected)?;
        let model = sections.get(10).map(EditModel::decode).transpose()?;
        let index = Self { sections, model };
        let word_count = lexicon.len();
        index.edits().validate(word_count)?;
        index.phonetics().validate(word_count)?;
        index.misspellings().validate(word_count)?;
        Ok(index)
    }

    pub fn language(&self) -> &str {
        self.sections.language()
    }

    pub fn edit_model(&self) -> Option<&EditModel> {
        self.model.as_ref()
    }

    pub fn decoded_len(&self) -> usize {
        self.sections.decoded_len()
    }

    pub fn sources(&self) -> &[Source] {
        self.sections.sources()
    }

    pub fn edit_posting_count(&self) -> u32 {
        self.sections.record_count(2)
    }

    pub fn phonetic_posting_count(&self) -> u32 {
        self.sections.record_count(5)
    }

    pub fn misspelling_pair_count(&self) -> u32 {
        self.sections.record_count(9)
    }

    /// Multiple probes can yield the same ID. Deduplicate before verifying distances.
    pub fn edit_postings(
        &self,
        query: &LookupKey,
        search: EditSearch,
    ) -> impl Iterator<Item = LexicalId> {
        self.edits().postings(query, search)
    }

    /// An ID matching both distinct query codes occurs twice.
    pub fn phonetic_postings(&self, codes: PhoneticCodes) -> impl Iterator<Item = LexicalId> {
        self.phonetics().postings(codes)
    }

    pub fn phonetic_codes(&self, id: LexicalId) -> Option<PhoneticCodes> {
        self.phonetics().codes(id)
    }

    /// Returns all distinct targets for an exact normalized query in lexical ID order.
    pub fn misspelling_targets(
        &self,
        query: &LookupKey,
    ) -> impl ExactSizeIterator<Item = LexicalId> {
        self.misspellings().targets(query)
    }

    fn edits(&self) -> EditIndex<'_> {
        EditIndex::new(
            self.sections.records(1).expect("validated edit directory"),
            self.sections.records(2).expect("validated edit postings"),
        )
    }

    fn phonetics(&self) -> PhoneticIndex<'_> {
        PhoneticIndex::new(
            self.sections.records(3).expect("validated phonetic codes"),
            self.sections
                .records(4)
                .expect("validated phonetic directory"),
            self.sections
                .records(5)
                .expect("validated phonetic postings"),
        )
    }

    fn misspellings(&self) -> MisspellingIndex<'_> {
        MisspellingIndex::new(
            self.sections.get(6).expect("validated misspelling queries"),
            self.sections
                .records(7)
                .expect("validated misspelling offsets"),
            self.sections.records(8).expect("validated target starts"),
            self.sections.records(9).expect("validated target IDs"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReadError;
    use crate::framing::Fixtures;

    #[test]
    fn when_the_lexicon_is_dropped_then_the_empty_reference_index_should_remain_queryable() {
        let bytes = Fixtures::correction();
        let query = LookupKey::new("cat");
        let codes = PhoneticCodes::for_query(&query);

        let (index, id) = {
            let inventory = Fixtures::lexicon();
            let lexicon = Lexicon::open(inventory, None).unwrap();
            let index =
                CorrectionIndex::open(&lexicon, bytes, Some(Fixtures::CORRECTION_DIGEST)).unwrap();
            (index, lexicon.id(&query).unwrap())
        };

        assert_eq!(
            index.edit_postings(&query, EditSearch::Correction).count(),
            0
        );
        assert_eq!(index.phonetic_postings(codes).count(), 0);
        assert!(!codes.shares_sound(index.phonetic_codes(id).unwrap()));
        assert_eq!(index.misspelling_targets(&query).len(), 0);
    }

    #[test]
    fn when_only_a_unigram_changes_then_open_should_reject_the_stale_index() {
        let mut inventory = Fixtures::packed_lexicon();
        inventory[136..140].copy_from_slice(&4_u32.to_le_bytes());
        let lexicon = Lexicon::open(Fixtures::encode(&inventory), None).unwrap();
        let bytes = Fixtures::correction();

        let error = CorrectionIndex::open(&lexicon, bytes, None).unwrap_err();

        assert_eq!(error, CorrectionError::Framing(ReadError::LexiconMismatch));
    }
}
