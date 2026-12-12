use crate::Sha256Digest;
use crate::framing::{LexiconFrame, ReadError};
use crate::string_table::{StringTable, StringTableError};
use spell_text::LookupKey;
use std::ops::Range;
use thiserror::Error;

#[derive(Debug)]
pub struct Lexicon<'a> {
    frame: LexiconFrame<'a>,
    words: StringTable<'a>,
    counts: &'a [[u8; 4]],
}

impl<'a> Lexicon<'a> {
    pub fn open(bytes: &'a [u8], expected: Option<Sha256Digest>) -> Result<Self, LexiconError> {
        let frame = LexiconFrame::open(bytes, expected)?;
        let section = |id| frame.sections().get(id).expect("validated lexicon section");
        let words = StringTable::read(section(1), section(2))?;
        let (counts, remainder) = section(3).as_chunks::<4>();
        assert!(remainder.is_empty(), "framing guarantees whole u32 counts");
        if counts.len() != words.len() {
            return Err(LexiconError::CountMismatch {
                words: words.len(),
                counts: counts.len(),
            });
        }
        Ok(Self {
            frame,
            words,
            counts,
        })
    }

    pub fn digest(&self) -> Sha256Digest {
        self.frame.digest()
    }

    pub(crate) fn frame(&self) -> &LexiconFrame<'a> {
        &self.frame
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn contains(&self, key: &LookupKey) -> bool {
        self.id(key).is_some()
    }

    pub fn id(&self, key: &LookupKey) -> Option<LexicalId> {
        self.words.find(key).map(LexicalId::from_index)
    }

    pub fn word(&self, id: LexicalId) -> Option<&'a str> {
        self.words.get(id.index())
    }

    pub fn frequency(&self, id: LexicalId) -> Option<u32> {
        self.counts.get(id.index()).copied().map(u32::from_le_bytes)
    }

    pub fn prefix_range(&self, prefix: &LookupKey) -> LexicalRange {
        LexicalRange(self.words.prefix_range(prefix))
    }
}

/// A zero-based word position, meaningful only within its originating lexicon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LexicalId(u32);

impl LexicalId {
    pub(crate) fn from_le_bytes(bytes: [u8; 4]) -> Self {
        Self(u32::from_le_bytes(bytes))
    }

    #[cfg(feature = "writer")]
    pub(crate) fn to_le_bytes(self) -> [u8; 4] {
        self.0.to_le_bytes()
    }

    pub(crate) fn from_index(index: usize) -> Self {
        Self(u32::try_from(index).expect("v1 word positions fit in u32"))
    }

    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone)]
pub struct LexicalRange(Range<usize>);

impl LexicalRange {
    pub fn iter(&self) -> impl ExactSizeIterator<Item = LexicalId> {
        self.0.clone().map(LexicalId::from_index)
    }

    pub fn contains(&self, id: LexicalId) -> bool {
        self.0.contains(&id.index())
    }

    pub(crate) fn bounds(&self) -> &Range<usize> {
        &self.0
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LexiconError {
    #[error(transparent)]
    Framing(#[from] ReadError),
    #[error(transparent)]
    Inventory(#[from] StringTableError),
    #[error("lexicon contains {words} words but {counts} unigram counts")]
    CountMismatch { words: usize, counts: usize },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::Fixtures;

    #[test]
    fn when_opening_the_reference_lexicon_then_ids_should_align_with_words_and_counts() {
        let bytes = Fixtures::lexicon();

        let lexicon = Lexicon::open(&bytes, Some(Fixtures::LEXICON_DIGEST)).unwrap();

        assert_eq!(lexicon.digest(), Fixtures::LEXICON_DIGEST);
        assert_eq!(lexicon.len(), 2);
        assert_eq!(lexicon.id(&LookupKey::new("a")), Some(LexicalId(0)));
        assert_eq!(lexicon.id(&LookupKey::new("CAT")), Some(LexicalId(1)));
        assert_eq!(lexicon.word(LexicalId(0)), Some("a"));
        assert_eq!(lexicon.word(LexicalId(1)), Some("cat"));
        assert_eq!(lexicon.frequency(LexicalId(0)), Some(3));
        assert_eq!(lexicon.frequency(LexicalId(1)), Some(7));
    }

    #[test]
    fn when_a_word_has_no_observations_then_it_should_still_be_a_member() {
        let mut bytes = Fixtures::lexicon();
        bytes[128..132].copy_from_slice(&0_u32.to_le_bytes());
        let known = LookupKey::new("a");
        let missing = LookupKey::new("dog");

        let lexicon = Lexicon::open(&bytes, None).unwrap();

        assert!(lexicon.contains(&known));
        assert_eq!(lexicon.frequency(lexicon.id(&known).unwrap()), Some(0));
        assert!(!lexicon.contains(&missing));
        assert_eq!(lexicon.id(&missing), None);
    }

    #[test]
    fn when_searching_by_prefix_then_ranges_should_yield_only_matching_ids() {
        let bytes = Fixtures::lexicon();
        let lexicon = Lexicon::open(&bytes, None).unwrap();

        let all = lexicon.prefix_range(&LookupKey::new(""));
        let matches = lexicon.prefix_range(&LookupKey::new("ca"));

        assert!(all.iter().eq([LexicalId(0), LexicalId(1)]));
        assert!(matches.iter().eq([LexicalId(1)]));
        assert!(!matches.contains(LexicalId(0)));
        assert!(matches.contains(LexicalId(1)));
        assert!(!matches.contains(LexicalId(2)));
    }

    #[test]
    fn when_the_inventory_is_empty_then_all_ids_should_be_out_of_bounds() {
        let bytes = Fixtures::empty_lexicon();

        let lexicon = Lexicon::open(&bytes, None).unwrap();

        assert!(lexicon.is_empty());
        assert_eq!(lexicon.word(LexicalId(0)), None);
        assert_eq!(lexicon.frequency(LexicalId(0)), None);
        assert_eq!(lexicon.prefix_range(&LookupKey::new("")).iter().len(), 0);
    }

    #[test]
    fn when_a_count_is_missing_from_a_valid_frame_then_open_should_reject_it() {
        let mut bytes = Fixtures::lexicon();
        bytes.truncate(132);
        bytes[16..20].copy_from_slice(&132_u32.to_le_bytes());
        bytes[96..100].copy_from_slice(&1_u32.to_le_bytes());

        let error = Lexicon::open(&bytes, None).unwrap_err();

        assert_eq!(
            error,
            LexiconError::CountMismatch {
                words: 2,
                counts: 1
            }
        );
    }
}
