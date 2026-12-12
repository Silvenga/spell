use crate::corrections::{
    CorrectionError, CorrectionSections, EditIndex, EditSearch, MisspellingIndex, PhoneticCodes,
    PhoneticIndex,
};
use crate::{LexicalId, Lexicon, Sha256Digest};
use spell_text::LookupKey;

#[derive(Debug)]
pub struct CorrectionIndex<'a> {
    edits: EditIndex<'a>,
    phonetics: PhoneticIndex<'a>,
    misspellings: MisspellingIndex<'a>,
}

impl<'a> CorrectionIndex<'a> {
    pub fn open(
        lexicon: &Lexicon,
        bytes: &'a [u8],
        expected: Option<Sha256Digest>,
    ) -> Result<Self, CorrectionError> {
        let frame = lexicon.frame().open_correction(bytes, expected)?;
        let sections = CorrectionSections::read(&frame);
        let word_count = lexicon.len();
        Ok(Self {
            edits: EditIndex::read(sections.edit_directory, sections.edit_postings, word_count)?,
            phonetics: PhoneticIndex::read(
                sections.phonetic_codes,
                sections.phonetic_directory,
                sections.phonetic_postings,
                word_count,
            )?,
            misspellings: MisspellingIndex::read(
                sections.misspelling_queries,
                sections.misspelling_offsets,
                sections.target_starts,
                sections.target_ids,
                word_count,
            )?,
        })
    }

    /// Multiple probes can yield the same ID. Deduplicate before verifying distances.
    pub fn edit_postings(
        &self,
        query: &LookupKey,
        search: EditSearch,
    ) -> impl Iterator<Item = LexicalId> {
        self.edits.postings(query, search)
    }

    /// An ID matching both distinct query codes occurs twice.
    pub fn phonetic_postings(&self, codes: PhoneticCodes) -> impl Iterator<Item = LexicalId> {
        self.phonetics.postings(codes)
    }

    pub fn phonetic_codes(&self, id: LexicalId) -> Option<PhoneticCodes> {
        self.phonetics.codes(id)
    }

    /// Returns all distinct targets for an exact normalized query in lexical ID order.
    pub fn misspelling_targets(
        &self,
        query: &LookupKey,
    ) -> impl ExactSizeIterator<Item = LexicalId> {
        self.misspellings.targets(query)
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
            let lexicon = Lexicon::open(&inventory, None).unwrap();
            let index =
                CorrectionIndex::open(&lexicon, &bytes, Some(Fixtures::CORRECTION_DIGEST)).unwrap();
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
        let mut inventory = Fixtures::lexicon();
        inventory[128..132].copy_from_slice(&4_u32.to_le_bytes());
        let lexicon = Lexicon::open(&inventory, None).unwrap();
        let bytes = Fixtures::correction();

        let error = CorrectionIndex::open(&lexicon, &bytes, None).unwrap_err();

        assert_eq!(error, CorrectionError::Framing(ReadError::LexiconMismatch));
    }
}
