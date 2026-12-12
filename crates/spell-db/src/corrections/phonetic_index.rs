use crate::LexicalId;
use crate::corrections::PhoneticCodes;
use std::ops::Range;
use thiserror::Error;

#[derive(Debug)]
pub struct PhoneticIndex<'a> {
    forward: &'a [[u8; 8]],
    directory: &'a [[u8; 8]],
    postings: &'a [[u8; 4]],
}

impl<'a> PhoneticIndex<'a> {
    pub fn read(
        forward: &'a [u8],
        directory: &'a [u8],
        postings: &'a [u8],
        word_count: usize,
    ) -> Result<Self, PhoneticIndexError> {
        let (forward, extra_codes) = forward.as_chunks::<8>();
        let (directory, extra_directory) = directory.as_chunks::<8>();
        let (postings, extra_postings) = postings.as_chunks::<4>();
        if !extra_codes.is_empty() || !extra_directory.is_empty() || !extra_postings.is_empty() {
            return Err(PhoneticIndexError::PartialRecord);
        }
        if forward.len() != word_count {
            return Err(PhoneticIndexError::CountMismatch {
                words: word_count,
                pairs: forward.len(),
            });
        }

        let mut expected = 0;
        for (id, record) in forward.iter().enumerate() {
            for code in PhoneticCodes::from_record(record).distinct() {
                let mut padding = code
                    .into_iter()
                    .skip_while(|byte| matches!(byte, b'A'..=b'Z' | b'0' | b' '));
                if padding.any(|byte| byte != 0) {
                    return Err(PhoneticIndexError::InvalidCode(id));
                }
                expected += 1;
            }
        }
        // Strict ordering and forward membership prove uniqueness. Equal counts prove coverage.
        if postings.len() != expected {
            return Err(PhoneticIndexError::PostingCount {
                expected,
                actual: postings.len(),
            });
        }
        if directory.first().map_or(postings.len(), Self::start) != 0 {
            return Err(PhoneticIndexError::OrphanPostings);
        }

        let index = Self {
            forward,
            directory,
            postings,
        };
        let mut previous = [0; 4];
        for (position, record) in directory.iter().enumerate() {
            let code: [u8; 4] = record[..4].try_into().unwrap();
            if code <= previous {
                return Err(PhoneticIndexError::CodeOrder(position));
            }
            previous = code;
            let range = index.range(position);
            if range.is_empty() || range.end > postings.len() {
                return Err(PhoneticIndexError::InvalidBounds(position));
            }
            let mut previous_id = None;
            for &bytes in &postings[range] {
                let id = u32::from_le_bytes(bytes);
                let pair = forward
                    .get(id as usize)
                    .ok_or(PhoneticIndexError::InvalidId(id))?;
                if previous_id.is_some_and(|previous| id <= previous) {
                    return Err(PhoneticIndexError::PostingOrder(position));
                }
                if !PhoneticCodes::from_record(pair).pair().contains(&code) {
                    return Err(PhoneticIndexError::InconsistentPosting { position, id });
                }
                previous_id = Some(id);
            }
        }
        Ok(index)
    }

    pub fn codes(&self, id: LexicalId) -> Option<PhoneticCodes> {
        self.forward.get(id.index()).map(PhoneticCodes::from_record)
    }

    pub fn postings(&self, codes: PhoneticCodes) -> impl Iterator<Item = LexicalId> {
        codes
            .distinct()
            .filter_map(|code| {
                self.directory
                    .binary_search_by(|entry| entry[..4].cmp(&code))
                    .ok()
            })
            .flat_map(|position| &self.postings[self.range(position)])
            .map(|&bytes| LexicalId::from_index(u32::from_le_bytes(bytes) as usize))
    }

    fn start(record: &[u8; 8]) -> usize {
        u32::from_le_bytes(record[4..].try_into().unwrap()) as usize
    }

    fn range(&self, position: usize) -> Range<usize> {
        let start = Self::start(&self.directory[position]);
        let end = self
            .directory
            .get(position + 1)
            .map_or(self.postings.len(), Self::start);
        start..end
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PhoneticIndexError {
    #[error("partial phonetic record or posting")]
    PartialRecord,
    #[error("lexicon contains {words} words but phonetic index contains {pairs} code pairs")]
    CountMismatch { words: usize, pairs: usize },
    #[error("invalid phonetic code at lexical ID {0}")]
    InvalidCode(usize),
    #[error("expected {expected} phonetic postings but found {actual}")]
    PostingCount { expected: usize, actual: usize },
    #[error("phonetic postings precede the first bucket")]
    OrphanPostings,
    #[error("empty or out-of-order phonetic code at directory index {0}")]
    CodeOrder(usize),
    #[error("invalid posting bounds for phonetic bucket {0}")]
    InvalidBounds(usize),
    #[error("phonetic posting ID {0} is outside the lexicon")]
    InvalidId(u32),
    #[error("posting IDs are not strictly increasing in phonetic bucket {0}")]
    PostingOrder(usize),
    #[error("phonetic bucket {position} does not match the codes at lexical ID {id}")]
    InconsistentPosting { position: usize, id: u32 },
}

#[cfg(test)]
mod tests {
    use super::*;
    use spell_text::LookupKey;

    #[test]
    fn when_only_the_alternate_matches_then_the_word_should_supply_sound_evidence() {
        let forward = b"SNXRSNKR";
        let directory = b"SNKR\0\0\0\0SNXR\x01\0\0\0";
        let index = PhoneticIndex::read(forward, directory, &[0; 8], 1).unwrap();
        let query = PhoneticCodes::for_query(&LookupKey::new("Syncorized"));
        let target = LexicalId::from_index(0);

        let hits = index.postings(query);

        assert!(hits.eq([target]));
        assert!(query.shares_sound(index.codes(target).unwrap()));
    }

    #[test]
    fn when_codes_have_invalid_symbols_or_padding_then_read_should_reject_them() {
        for forward in [b"a\0\0\0SNKR", b"SNKRS\0KR", b"SNKRS1KR"] {
            let result = PhoneticIndex::read(forward, &[], &[], 1);

            assert_eq!(result.unwrap_err(), PhoneticIndexError::InvalidCode(0));
        }
    }

    #[test]
    fn when_the_inversion_is_inconsistent_then_read_should_reject_it() {
        let forward = b"SNKRSNKRSNKRSNKR";
        let directory = b"SNKR\0\0\0\0";

        let missing = PhoneticIndex::read(forward, directory, &[0; 4], 2);
        let duplicate = PhoneticIndex::read(forward, directory, &[0; 8], 2);
        let unknown = PhoneticIndex::read(forward, directory, b"\0\0\0\0\x02\0\0\0", 2);
        let wrong = PhoneticIndex::read(forward, b"SNXR\0\0\0\0", b"\0\0\0\0\x01\0\0\0", 2);

        assert_eq!(
            missing.unwrap_err(),
            PhoneticIndexError::PostingCount {
                expected: 2,
                actual: 1
            }
        );
        assert_eq!(duplicate.unwrap_err(), PhoneticIndexError::PostingOrder(0));
        assert_eq!(unknown.unwrap_err(), PhoneticIndexError::InvalidId(2));
        assert_eq!(
            wrong.unwrap_err(),
            PhoneticIndexError::InconsistentPosting { position: 0, id: 0 }
        );
    }
}
