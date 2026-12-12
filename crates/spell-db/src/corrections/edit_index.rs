use crate::LexicalId;
use crate::corrections::{EditKey, EditSearch};
use spell_text::LookupKey;
use thiserror::Error;

#[derive(Debug)]
pub struct EditIndex<'a> {
    directory: &'a [[u8; 16]],
    postings: &'a [[u8; 4]],
}

impl<'a> EditIndex<'a> {
    pub fn read(
        directory: &'a [u8],
        postings: &'a [u8],
        word_count: usize,
    ) -> Result<Self, EditIndexError> {
        let (directory, extra_directory) = directory.as_chunks::<16>();
        let (postings, extra_postings) = postings.as_chunks::<4>();
        if !extra_directory.is_empty() || !extra_postings.is_empty() {
            return Err(EditIndexError::PartialRecord);
        }
        if directory.first().map_or(postings.len(), Self::start) != 0 {
            return Err(EditIndexError::OrphanPostings);
        }
        for &bytes in postings {
            let id = u32::from_le_bytes(bytes);
            if id as usize >= word_count {
                return Err(EditIndexError::InvalidId(id));
            }
        }

        let index = Self {
            directory,
            postings,
        };
        let mut previous = None;
        for (position, record) in directory.iter().enumerate() {
            let key = EditKey::from_encoded(Self::key(record))
                .ok_or(EditIndexError::InvalidKey(position))?;
            if previous.is_some_and(|previous| key <= previous) {
                return Err(EditIndexError::KeyOrder(position));
            }
            previous = Some(key);

            let (start, r2_end, end) = index.bounds(position);
            if start >= end || end > postings.len() || !(start..=end).contains(&r2_end) {
                return Err(EditIndexError::InvalidBounds(position));
            }
            let first = &postings[start..r2_end];
            let tail = &postings[r2_end..end];
            for slice in [first, tail] {
                let ids = slice.iter().copied().map(u32::from_le_bytes);
                if !ids.is_sorted_by(|left, right| left < right) {
                    return Err(EditIndexError::PostingOrder(position));
                }
            }
            for &bytes in first {
                let id = u32::from_le_bytes(bytes);
                if tail
                    .binary_search_by_key(&id, |&value| u32::from_le_bytes(value))
                    .is_ok()
                {
                    return Err(EditIndexError::OverlappingSlices(position));
                }
            }
        }
        Ok(index)
    }

    pub fn postings(
        &self,
        query: &LookupKey,
        search: EditSearch,
    ) -> impl Iterator<Item = LexicalId> {
        let first_only = search == EditSearch::Correction;
        EditKey::probes(query, search)
            .into_iter()
            .filter_map(|key| {
                self.directory
                    .binary_search_by_key(&key.encoded(), Self::key)
                    .ok()
            })
            .flat_map(move |position| {
                let (start, r2_end, end) = self.bounds(position);
                let limit = if first_only { r2_end } else { end };
                &self.postings[start..limit]
            })
            .map(|&bytes| LexicalId::from_index(u32::from_le_bytes(bytes) as usize))
    }

    fn key(record: &[u8; 16]) -> u64 {
        u64::from_le_bytes(record[..8].try_into().unwrap())
    }

    fn start(record: &[u8; 16]) -> usize {
        u32::from_le_bytes(record[8..12].try_into().unwrap()) as usize
    }

    fn bounds(&self, position: usize) -> (usize, usize, usize) {
        let record = &self.directory[position];
        let start = Self::start(record);
        let r2_end = u32::from_le_bytes(record[12..].try_into().unwrap()) as usize;
        let end = self
            .directory
            .get(position + 1)
            .map_or(self.postings.len(), Self::start);
        (start, r2_end, end)
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum EditIndexError {
    #[error("partial edit directory record or posting")]
    PartialRecord,
    #[error("edit postings precede the first bucket")]
    OrphanPostings,
    #[error("invalid edit key at directory index {0}")]
    InvalidKey(usize),
    #[error("edit key at directory index {0} does not follow the preceding key")]
    KeyOrder(usize),
    #[error("invalid posting bounds for edit bucket {0}")]
    InvalidBounds(usize),
    #[error("edit posting ID {0} is outside the lexicon")]
    InvalidId(u32),
    #[error("posting IDs are not strictly increasing within a slice of edit bucket {0}")]
    PostingOrder(usize),
    #[error("an ID occurs in both slices of edit bucket {0}")]
    OverlappingSlices(usize),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_either_slice_is_empty_then_queries_should_still_respect_the_boundary() {
        let directory = [0_u32, 0, 0, 1, 1, 0, 1, 1].map(u32::to_le_bytes);
        let postings = [0_u32, 1].map(u32::to_le_bytes);
        let query = LookupKey::new("a");

        let index = EditIndex::read(directory.as_flattened(), postings.as_flattened(), 2).unwrap();

        let first = LexicalId::from_index(0);
        let second = LexicalId::from_index(1);
        assert!(index.postings(&query, EditSearch::Correction).eq([first]));
        assert!(
            index
                .postings(&query, EditSearch::WidenedCorrection)
                .eq([first, second])
        );
    }

    #[test]
    fn when_the_directory_is_malformed_then_read_should_reject_it() {
        let postings = [0_u32, 1].map(u32::to_le_bytes);
        let cases = [
            ([32, 0, 0, 1, 33, 0, 1, 2], EditIndexError::InvalidKey(0)),
            ([1, 0, 0, 1, 1, 0, 1, 2], EditIndexError::KeyOrder(1)),
            ([0, 0, 1, 1, 1, 0, 1, 2], EditIndexError::OrphanPostings),
            ([0, 0, 0, 0, 1, 0, 0, 2], EditIndexError::InvalidBounds(0)),
            ([0, 0, 0, 1, 1, 0, 3, 3], EditIndexError::InvalidBounds(0)),
            ([0, 0, 0, 2, 1, 0, 1, 2], EditIndexError::InvalidBounds(0)),
            ([0, 0, 0, 1, 1, 0, 1, 0], EditIndexError::InvalidBounds(1)),
        ];

        for (words, expected) in cases {
            let directory = words.map(u32::to_le_bytes);
            let result = EditIndex::read(directory.as_flattened(), postings.as_flattened(), 2);

            assert_eq!(result.unwrap_err(), expected);
        }
    }

    #[test]
    fn when_postings_are_invalid_then_read_should_reject_them() {
        let directory = [1_u32, 0, 0, 2].map(u32::to_le_bytes);
        let cases = [
            ([0_u32, 1, 2, 4], EditIndexError::InvalidId(4)),
            ([1, 0, 2, 3], EditIndexError::PostingOrder(0)),
            ([0, 1, 2, 2], EditIndexError::PostingOrder(0)),
            ([0, 3, 1, 3], EditIndexError::OverlappingSlices(0)),
        ];

        for (ids, expected) in cases {
            let postings = ids.map(u32::to_le_bytes);
            let result = EditIndex::read(directory.as_flattened(), postings.as_flattened(), 4);

            assert_eq!(result.unwrap_err(), expected);
        }
    }
}
