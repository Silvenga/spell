use crate::corrections::{PhoneticCodes, PhoneticCodesBytes, PhoneticRecord, PhoneticRecordBytes};
use crate::inventory::LexicalIdBytes;
use crate::{BuildError, Lexicon};

pub struct PhoneticIndexBuilder {
    forward: Vec<PhoneticCodesBytes>,
    directory: Vec<PhoneticRecordBytes>,
    postings: Vec<LexicalIdBytes>,
}

impl PhoneticIndexBuilder {
    const MAX_WORDS: usize = u32::MAX as usize / size_of::<PhoneticCodesBytes>();
    const MAX_BUCKETS: usize = u32::MAX as usize / size_of::<PhoneticRecordBytes>();

    pub fn build(lexicon: &Lexicon) -> Result<Self, BuildError> {
        if lexicon.len() > Self::MAX_WORDS {
            return Err(BuildError::PhoneticIndexOverflow);
        }
        let mut forward = Vec::new();
        forward.try_reserve_exact(lexicon.len())?;
        let mut entries = Vec::new();
        for (id, word) in lexicon.entries() {
            let codes = PhoneticCodes::encode(word).ok_or(BuildError::NonAsciiWord(id.index()))?;
            forward.push(codes.to_bytes());
            entries.try_reserve(2)?;
            entries.extend(codes.distinct().map(|code| (code, id)));
        }
        entries.sort_unstable();

        let mut directory = Vec::new();
        let mut postings = Vec::new();
        postings.try_reserve_exact(entries.len())?;
        for bucket in entries.chunk_by(|left, right| left.0 == right.0) {
            if directory.len() == Self::MAX_BUCKETS {
                return Err(BuildError::PhoneticIndexOverflow);
            }
            let record = PhoneticRecord {
                code: bucket[0].0,
                start: postings.len() as u32,
            };
            directory.try_reserve(1)?;
            directory.push(record.to_le_bytes());
            postings.extend(bucket.iter().map(|&(_, id)| id.to_le_bytes()));
        }
        Ok(Self {
            forward,
            directory,
            postings,
        })
    }

    pub fn forward(&self) -> &[PhoneticCodesBytes] {
        &self.forward
    }

    pub fn directory(&self) -> &[PhoneticRecordBytes] {
        &self.directory
    }

    pub fn postings(&self) -> &[LexicalIdBytes] {
        &self.postings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LexiconBuilder;
    use crate::corrections::phonetic_index::PhoneticIndex;
    use spell_text::LookupKey;

    #[test]
    fn when_codes_are_absent_or_repeated_then_only_distinct_nonempty_pairs_should_be_inverted() {
        let words = ["h", "raj", "synchronized", "syncorized"].map(LookupKey::new);
        let bytes = LexiconBuilder::build(words.iter().map(|word| (word, 0))).unwrap();
        let lexicon = Lexicon::open(&bytes, None).unwrap();

        let built = PhoneticIndexBuilder::build(&lexicon).unwrap();
        let index = PhoneticIndex::read(
            built.forward(),
            built.directory(),
            built.postings(),
            lexicon.len(),
        )
        .unwrap();

        let expected = [1_u32, 1, 2, 3, 2].map(u32::to_le_bytes);
        assert_eq!(built.postings(), expected);
        for word in &words {
            let id = lexicon.id(word).unwrap();
            assert_eq!(index.codes(id), Some(PhoneticCodes::for_query(word)));
        }
    }

    #[test]
    fn when_a_non_ascii_suffix_follows_the_edit_prefix_then_phonetic_construction_should_fail() {
        let word = LookupKey::new("abcdefg\u{f8}");
        let bytes = LexiconBuilder::build([(&word, 0)]).unwrap();
        let lexicon = Lexicon::open(&bytes, None).unwrap();

        let result = PhoneticIndexBuilder::build(&lexicon);

        assert_eq!(result.err(), Some(BuildError::NonAsciiWord(0)));
    }
}
