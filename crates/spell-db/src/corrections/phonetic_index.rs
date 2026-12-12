use crate::LexicalId;
use crate::corrections::{PhoneticCodes, PhoneticCodesBytes, PhoneticRecord, PhoneticRecordBytes};
use crate::inventory::LexicalIdBytes;
use std::ops::Range;
use thiserror::Error;

#[derive(Debug)]
pub struct PhoneticIndex<'a> {
    forward: &'a [PhoneticCodesBytes],
    directory: &'a [PhoneticRecordBytes],
    postings: &'a [LexicalIdBytes],
}

impl<'a> PhoneticIndex<'a> {
    pub fn read(
        forward: &'a [PhoneticCodesBytes],
        directory: &'a [PhoneticRecordBytes],
        postings: &'a [LexicalIdBytes],
        word_count: usize,
    ) -> Result<Self, PhoneticIndexError> {
        if forward.len() != word_count {
            return Err(PhoneticIndexError::CountMismatch {
                words: word_count,
                pairs: forward.len(),
            });
        }

        let mut expected = 0;
        for (id, record) in forward.iter().enumerate() {
            for code in PhoneticCodes::read(record).distinct() {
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
        let index = Self {
            forward,
            directory,
            postings,
        };
        if index.start(0) != 0 {
            return Err(PhoneticIndexError::OrphanPostings);
        }

        let mut previous = [0; 4];
        for (position, record) in directory.iter().enumerate() {
            let code = PhoneticRecord::read(record).code;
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
                if !PhoneticCodes::read(pair).contains(&code) {
                    return Err(PhoneticIndexError::InconsistentPosting { position, id });
                }
                previous_id = Some(id);
            }
        }
        Ok(index)
    }

    pub fn codes(&self, id: LexicalId) -> Option<PhoneticCodes> {
        self.forward.get(id.index()).map(PhoneticCodes::read)
    }

    pub fn postings(&self, codes: PhoneticCodes) -> impl Iterator<Item = LexicalId> {
        codes
            .distinct()
            .filter_map(|code| {
                self.directory
                    .binary_search_by_key(&code, |bytes| PhoneticRecord::read(bytes).code)
                    .ok()
            })
            .flat_map(|position| &self.postings[self.range(position)])
            .map(|&bytes| LexicalId::from_le_bytes(bytes))
    }

    fn start(&self, position: usize) -> usize {
        self.directory
            .get(position)
            .map_or(self.postings.len(), |bytes| {
                PhoneticRecord::read(bytes).start as usize
            })
    }

    fn range(&self, position: usize) -> Range<usize> {
        self.start(position)..self.start(position + 1)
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
    use std::slice;

    #[test]
    fn when_only_the_alternate_matches_then_the_word_should_supply_sound_evidence() {
        let forward = [*b"SNXRSNKR"];
        let directory = [*b"SNKR\0\0\0\0", *b"SNXR\x01\0\0\0"];
        let index = PhoneticIndex::read(&forward, &directory, &[[0; 4]; 2], 1).unwrap();
        let query = PhoneticCodes::for_query(&LookupKey::new("Syncorized"));
        let target = LexicalId::from_le_bytes(0_u32.to_le_bytes());

        let hits = index.postings(query);

        assert!(hits.eq([target]));
        assert!(query.shares_sound(index.codes(target).unwrap()));
    }

    #[test]
    fn when_codes_have_invalid_symbols_or_padding_then_read_should_reject_them() {
        for forward in [b"a\0\0\0SNKR", b"SNKRS\0KR", b"SNKRS1KR"] {
            let result = PhoneticIndex::read(slice::from_ref(forward), &[], &[], 1);

            assert_eq!(result.unwrap_err(), PhoneticIndexError::InvalidCode(0));
        }
    }

    #[test]
    fn when_the_inversion_is_inconsistent_then_read_should_reject_it() {
        let forward = [*b"SNKRSNKR"; 2];
        let directory = [*b"SNKR\0\0\0\0"];
        let wrong_code = [*b"SNXR\0\0\0\0"];
        let unknown_ids = [0, 2].map(u32::to_le_bytes);
        let ids = [0, 1].map(u32::to_le_bytes);

        let missing = PhoneticIndex::read(&forward, &directory, &ids[..1], 2);
        let duplicate = PhoneticIndex::read(&forward, &directory, &[[0; 4]; 2], 2);
        let unknown = PhoneticIndex::read(&forward, &directory, &unknown_ids, 2);
        let wrong = PhoneticIndex::read(&forward, &wrong_code, &ids, 2);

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
