use crate::LexicalId;
use crate::string_table::{StringTable, StringTableError};
use spell_text::LookupKey;
use thiserror::Error;

#[derive(Debug)]
pub struct MisspellingIndex<'a> {
    queries: StringTable<'a>,
    starts: &'a [[u8; 4]],
    targets: &'a [[u8; 4]],
}

impl<'a> MisspellingIndex<'a> {
    pub fn read(
        blob: &'a [u8],
        offsets: &'a [u8],
        starts: &'a [u8],
        targets: &'a [u8],
        word_count: usize,
    ) -> Result<Self, MisspellingIndexError> {
        let queries = StringTable::read(blob, offsets)?;
        let (starts, extra_starts) = starts.as_chunks::<4>();
        let (targets, extra_targets) = targets.as_chunks::<4>();
        if !extra_starts.is_empty() || !extra_targets.is_empty() {
            return Err(MisspellingIndexError::PartialRecord);
        }
        if starts.len() != queries.len() + 1 || starts[0] != [0; 4] {
            return Err(MisspellingIndexError::InvalidStarts);
        }

        let mut start = 0;
        for (index, &bytes) in starts[1..].iter().enumerate() {
            let end = u32::from_le_bytes(bytes) as usize;
            if end <= start || end > targets.len() {
                return Err(MisspellingIndexError::InvalidRange(index));
            }
            let mut previous = None;
            for &target in &targets[start..end] {
                let id = u32::from_le_bytes(target);
                if id as usize >= word_count {
                    return Err(MisspellingIndexError::InvalidId(id));
                }
                if previous.is_some_and(|previous| id <= previous) {
                    return Err(MisspellingIndexError::TargetOrder(index));
                }
                previous = Some(id);
            }
            start = end;
        }
        if start != targets.len() {
            return Err(MisspellingIndexError::InvalidStarts);
        }
        Ok(Self {
            queries,
            starts,
            targets,
        })
    }

    pub fn targets(&self, query: &LookupKey) -> impl ExactSizeIterator<Item = LexicalId> {
        let matches = match self.queries.find(query) {
            Some(index) => {
                let start = u32::from_le_bytes(self.starts[index]) as usize;
                let end = u32::from_le_bytes(self.starts[index + 1]) as usize;
                &self.targets[start..end]
            }
            None => &[],
        };
        matches
            .iter()
            .map(|&bytes| LexicalId::from_index(u32::from_le_bytes(bytes) as usize))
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
        let index = MisspellingIndex::read(&[], &[0; 4], &[0; 4], &[], 0).unwrap();

        assert_eq!(index.targets(&LookupKey::new("fiel")).len(), 0);
    }

    #[test]
    fn when_target_ranges_do_not_partition_the_postings_then_read_should_reject_them() {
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

            let result = MisspellingIndex::read(
                b"ab",
                offsets.as_flattened(),
                starts.as_flattened(),
                targets.as_flattened(),
                3,
            );

            assert!(result.is_err());
        }
    }

    #[test]
    fn when_target_ids_are_invalid_then_read_should_reject_them() {
        let offsets = [0_u32, 4].map(u32::to_le_bytes);
        let starts = [0_u32, 2].map(u32::to_le_bytes);
        for (ids, expected) in [
            ([0_u32, 2], MisspellingIndexError::InvalidId(2)),
            ([1, 0], MisspellingIndexError::TargetOrder(0)),
            ([0, 0], MisspellingIndexError::TargetOrder(0)),
        ] {
            let targets = ids.map(u32::to_le_bytes);

            let result = MisspellingIndex::read(
                b"fiel",
                offsets.as_flattened(),
                starts.as_flattened(),
                targets.as_flattened(),
                2,
            );

            assert_eq!(result.unwrap_err(), expected);
        }
    }
}
