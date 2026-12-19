use crate::framing::LexiconFrame;
use crate::inventory::{LexicalId, LexicalRange, LexiconError};
use crate::strings::StringTable;
use crate::{Sha256Digest, Source};
use spell_text::LookupKey;

#[derive(Debug)]
pub struct Lexicon {
    frame: LexiconFrame,
}

impl Lexicon {
    pub fn open(bytes: Vec<u8>, expected: Option<Sha256Digest>) -> Result<Self, LexiconError> {
        let frame = LexiconFrame::open(bytes, expected)?;
        let lexicon = Self { frame };
        let words = lexicon.words();
        words.validate()?;
        if lexicon.len() != words.len() {
            return Err(LexiconError::CountMismatch {
                words: words.len(),
                counts: lexicon.len(),
            });
        }
        Ok(lexicon)
    }

    pub fn digest(&self) -> Sha256Digest {
        self.frame.digest()
    }

    pub fn decoded_len(&self) -> usize {
        self.frame.sections().decoded_len()
    }

    pub fn language(&self) -> &str {
        self.frame.sections().language()
    }

    pub fn sources(&self) -> &[Source] {
        self.frame.sections().sources()
    }

    pub fn len(&self) -> usize {
        self.counts().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn contains(&self, key: &LookupKey) -> bool {
        self.id(key).is_some()
    }

    pub fn id(&self, key: &LookupKey) -> Option<LexicalId> {
        self.words().find(key).map(LexicalId::from_index)
    }

    pub fn word(&self, id: LexicalId) -> Option<&str> {
        self.words().get(id.index())
    }

    pub fn frequency(&self, id: LexicalId) -> Option<u32> {
        self.counts()
            .get(id.index())
            .copied()
            .map(u32::from_le_bytes)
    }

    pub fn prefix_range(&self, prefix: &LookupKey) -> LexicalRange {
        LexicalRange::new(self.words().prefix_range(prefix))
    }

    pub(crate) fn frame(&self) -> &LexiconFrame {
        &self.frame
    }

    #[cfg(feature = "writer")]
    pub(crate) fn entries(&self) -> impl ExactSizeIterator<Item = (LexicalId, &str)> {
        let words = self.words();
        (0..self.len()).map(move |index| {
            let word = words.get(index).expect("position in this inventory");
            (LexicalId::from_index(index), word)
        })
    }

    fn words(&self) -> StringTable<'_> {
        let sections = self.frame.sections();
        StringTable::new(
            sections.get(1).expect("validated inventory bytes"),
            sections.records(2).expect("validated inventory offsets"),
        )
    }

    fn counts(&self) -> &[[u8; 4]] {
        self.frame
            .sections()
            .records(3)
            .expect("validated unigram counts")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::Fixtures;

    #[test]
    fn when_opening_the_reference_lexicon_then_ids_should_align_with_words_and_counts() {
        let bytes = Fixtures::lexicon();
        let [first, second] = [0, 1].map(LexicalId::from_index);

        let lexicon = Lexicon::open(bytes, Some(Fixtures::LEXICON_DIGEST)).unwrap();

        assert_eq!(lexicon.digest(), Fixtures::LEXICON_DIGEST);
        assert_eq!(lexicon.len(), 2);
        assert_eq!(lexicon.id(&LookupKey::new("a")), Some(first));
        assert_eq!(lexicon.id(&LookupKey::new("CAT")), Some(second));
        assert_eq!(lexicon.word(first), Some("a"));
        assert_eq!(lexicon.word(second), Some("cat"));
        assert_eq!(lexicon.frequency(first), Some(3));
        assert_eq!(lexicon.frequency(second), Some(7));
    }

    #[test]
    fn when_a_word_has_no_observations_then_it_should_still_be_a_member() {
        let mut bytes = Fixtures::packed_lexicon();
        bytes[136..140].copy_from_slice(&0_u32.to_le_bytes());
        let known = LookupKey::new("a");
        let missing = LookupKey::new("dog");

        let lexicon = Lexicon::open(Fixtures::encode(&bytes), None).unwrap();

        assert!(lexicon.contains(&known));
        assert_eq!(lexicon.frequency(lexicon.id(&known).unwrap()), Some(0));
        assert!(!lexicon.contains(&missing));
        assert_eq!(lexicon.id(&missing), None);
    }

    #[test]
    fn when_searching_by_prefix_then_ranges_should_yield_only_matching_ids() {
        let bytes = Fixtures::lexicon();
        let lexicon = Lexicon::open(bytes, None).unwrap();
        let [first, second, end] = [0, 1, 2].map(LexicalId::from_index);

        let all = lexicon.prefix_range(&LookupKey::new(""));
        let matches = lexicon.prefix_range(&LookupKey::new("ca"));

        assert!(all.iter().eq([first, second]));
        assert!(matches.iter().eq([second]));
        assert!(!matches.contains(first));
        assert!(matches.contains(second));
        assert!(!matches.contains(end));
    }

    #[test]
    fn when_the_inventory_is_empty_then_all_ids_should_be_out_of_bounds() {
        let bytes = Fixtures::empty_lexicon();

        let lexicon = Lexicon::open(bytes, None).unwrap();

        assert!(lexicon.is_empty());
        assert_eq!(lexicon.word(LexicalId::from_index(0)), None);
        assert_eq!(lexicon.frequency(LexicalId::from_index(0)), None);
        assert_eq!(lexicon.prefix_range(&LookupKey::new("")).iter().len(), 0);
    }

    #[test]
    fn when_a_count_is_missing_from_a_valid_frame_then_open_should_reject_it() {
        let mut bytes = Fixtures::packed_lexicon();
        bytes.truncate(140);
        bytes[16..20].copy_from_slice(&140_u32.to_le_bytes());
        bytes[104..108].copy_from_slice(&1_u32.to_le_bytes());

        let error = Lexicon::open(Fixtures::encode(&bytes), None).unwrap_err();

        assert_eq!(
            error,
            LexiconError::CountMismatch {
                words: 2,
                counts: 1
            }
        );
    }
}
