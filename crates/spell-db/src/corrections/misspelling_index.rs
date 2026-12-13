use crate::LexicalId;
use crate::inventory::LexicalIdBytes;
use crate::strings::{StringOffset, StringTable, StringTableError};
use spell_text::LookupKey;
use std::ops::Range;
use thiserror::Error;

pub type TargetStart = [u8; 4];

#[derive(Debug)]
pub struct MisspellingIndex<'a> {
    queries: StringTable<'a>,
    starts: &'a [TargetStart],
    targets: &'a [LexicalIdBytes],
}

impl<'a> MisspellingIndex<'a> {
    pub fn new(
        blob: &'a [u8],
        offsets: &'a [StringOffset],
        starts: &'a [TargetStart],
        targets: &'a [LexicalIdBytes],
    ) -> Self {
        Self {
            queries: StringTable::new(blob, offsets),
            starts,
            targets,
        }
    }

    pub fn validate(&self, word_count: usize) -> Result<(), MisspellingIndexError> {
        self.queries.validate()?;
        if self.starts.len() != self.queries.len() + 1 || self.start(0) != 0 {
            return Err(MisspellingIndexError::InvalidStarts);
        }

        for position in 0..self.queries.len() {
            let range = self.range(position);
            if range.is_empty() || range.end > self.targets.len() {
                return Err(MisspellingIndexError::InvalidRange(position));
            }
            let mut previous = None;
            for &target in &self.targets[range] {
                let id = u32::from_le_bytes(target);
                if id as usize >= word_count {
                    return Err(MisspellingIndexError::InvalidId(id));
                }
                if previous.is_some_and(|previous| id <= previous) {
                    return Err(MisspellingIndexError::TargetOrder(position));
                }
                previous = Some(id);
            }
        }
        if self.start(self.queries.len()) != self.targets.len() {
            return Err(MisspellingIndexError::InvalidStarts);
        }
        Ok(())
    }

    pub fn targets(&self, query: &LookupKey) -> impl ExactSizeIterator<Item = LexicalId> + use<'a> {
        let matches = match self.queries.find(query) {
            Some(position) => &self.targets[self.range(position)],
            None => &[],
        };
        matches.iter().map(|&bytes| LexicalId::from_le_bytes(bytes))
    }

    fn start(&self, position: usize) -> usize {
        u32::from_le_bytes(self.starts[position]) as usize
    }

    fn range(&self, position: usize) -> Range<usize> {
        self.start(position)..self.start(position + 1)
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MisspellingIndexError {
    #[error(transparent)]
    Queries(#[from] StringTableError),
    #[error("partial misspelling start or target ID")]
    PartialRecord,
    #[error("misspelling starts must cover all targets with one range per query")]
    InvalidStarts,
    #[error("invalid target range for misspelling {0}")]
    InvalidRange(usize),
    #[error("misspelling target ID {0} is outside the lexicon")]
    InvalidId(u32),
    #[error("target IDs for misspelling {0} are not strictly increasing")]
    TargetOrder(usize),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_there_are_no_mappings_then_lookup_should_return_no_targets() {
        let index = MisspellingIndex::new(&[], &[[0; 4]], &[[0; 4]], &[]);
        index.validate(0).unwrap();

        assert_eq!(index.targets(&LookupKey::new("fiel")).len(), 0);
    }

    #[test]
    fn when_target_ranges_do_not_partition_the_postings_then_validation_should_reject_them() {
        let offsets = [0_u32, 1, 2].map(u32::to_le_bytes);
        let targets = [0_u32, 1, 2].map(u32::to_le_bytes);
        for values in [
            &[0_u32, 3][..],
            &[1, 2, 3],
            &[0, 2, 2],
            &[0, 1, 4],
            &[0, 1, 2],
        ] {
            let starts: Vec<_> = values.iter().copied().map(u32::to_le_bytes).collect();

            let result = MisspellingIndex::new(b"ab", &offsets, &starts, &targets).validate(3);

            assert!(result.is_err());
        }
    }

    #[test]
    fn when_target_ids_are_invalid_then_validation_should_reject_them() {
        let offsets = [0_u32, 4].map(u32::to_le_bytes);
        let starts = [0_u32, 2].map(u32::to_le_bytes);
        for (ids, expected) in [
            ([0_u32, 2], MisspellingIndexError::InvalidId(2)),
            ([1, 0], MisspellingIndexError::TargetOrder(0)),
            ([0, 0], MisspellingIndexError::TargetOrder(0)),
        ] {
            let targets = ids.map(u32::to_le_bytes);

            let result = MisspellingIndex::new(b"fiel", &offsets, &starts, &targets).validate(2);

            assert_eq!(result.unwrap_err(), expected);
        }
    }
}
