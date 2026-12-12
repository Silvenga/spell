use crate::corrections::PhoneticCodes;
use crate::{BuildError, LexicalId, Lexicon};

pub struct PhoneticIndexBuilder {
    forward: Vec<[u8; 4]>,
    directory: Vec<u8>,
    postings: Vec<[u8; 4]>,
}

impl PhoneticIndexBuilder {
    pub fn build(lexicon: &Lexicon) -> Result<Self, BuildError> {
        if lexicon.len() > u32::MAX as usize / 8 {
            return Err(BuildError::PhoneticIndexOverflow);
        }
        let mut forward = Vec::new();
        forward.try_reserve_exact(lexicon.len() * 2)?;
        let mut entries = Vec::new();
        for index in 0..lexicon.len() {
            let id = LexicalId::from_index(index);
            let word = lexicon.word(id).expect("ID from this lexicon");
            let codes = PhoneticCodes::encode(word).ok_or(BuildError::NonAsciiWord(index))?;
            forward.extend(codes.pair());
            entries.try_reserve(2)?;
            entries.extend(codes.distinct().map(|code| (code, index as u32)));
        }
        entries.sort_unstable();

        let mut directory = Vec::new();
        let mut postings = Vec::new();
        postings.try_reserve_exact(entries.len())?;
        for bucket in entries.chunk_by(|left, right| left.0 == right.0) {
            if directory.len() > u32::MAX as usize - 8 {
                return Err(BuildError::PhoneticIndexOverflow);
            }
            directory.try_reserve(8)?;
            directory.extend(bucket[0].0);
            directory.extend((postings.len() as u32).to_le_bytes());
            postings.extend(bucket.iter().map(|&(_, id)| id.to_le_bytes()));
        }
        Ok(Self {
            forward,
            directory,
            postings,
        })
    }

    pub fn forward(&self) -> &[u8] {
        self.forward.as_flattened()
    }

    pub fn directory(&self) -> &[u8] {
        &self.directory
    }

    pub fn postings(&self) -> &[u8] {
        self.postings.as_flattened()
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
        assert_eq!(built.postings(), expected.as_flattened());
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
