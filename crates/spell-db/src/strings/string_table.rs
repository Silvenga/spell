use crate::strings::StringTableError;
use spell_text::LookupKey;
use std::ops::Range;

pub type StringOffset = [u8; 4];

#[derive(Debug)]
pub struct StringTable<'a> {
    blob: &'a [u8],
    offsets: &'a [StringOffset],
}

impl<'a> StringTable<'a> {
    pub fn new(blob: &'a [u8], offsets: &'a [StringOffset]) -> Self {
        Self { blob, offsets }
    }

    pub fn validate(&self) -> Result<(), StringTableError> {
        let blob = str::from_utf8(self.blob)?;
        if self.offsets.first() != Some(&0_u32.to_le_bytes()) {
            return Err(StringTableError::InvalidOffsets);
        }

        let mut start = 0;
        let mut previous = "";
        for index in 0..self.len() {
            let end = self.offset(index + 1);
            let key = blob
                .get(start..end)
                .filter(|key| !key.is_empty())
                .ok_or(StringTableError::InvalidRange(index))?;
            if key <= previous {
                return Err(StringTableError::InvalidOrder(index));
            }
            if LookupKey::new(key).as_str() != key {
                return Err(StringTableError::NotNormalized(index));
            }
            previous = key;
            start = end;
        }
        if start != blob.len() {
            return Err(StringTableError::InvalidOffsets);
        }
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.offsets.len() - 1
    }

    pub fn get(&self, index: usize) -> Option<&'a str> {
        (index < self.len()).then(|| str::from_utf8(self.key(index)).expect("validated key"))
    }

    pub fn find(&self, key: &LookupKey) -> Option<usize> {
        let key = key.as_str().as_bytes();
        let index = self.partition_point(0, |word| word < key);
        (index < self.len() && self.key(index) == key).then_some(index)
    }

    pub fn prefix_range(&self, prefix: &LookupKey) -> Range<usize> {
        let prefix = prefix.as_str().as_bytes();
        let start = self.partition_point(0, |word| word < prefix);
        let end = self.partition_point(start, |word| word.starts_with(prefix));
        start..end
    }

    fn key(&self, index: usize) -> &'a [u8] {
        &self.blob[self.offset(index)..self.offset(index + 1)]
    }

    fn offset(&self, index: usize) -> usize {
        u32::from_le_bytes(self.offsets[index]) as usize
    }

    fn partition_point(&self, mut start: usize, before: impl Fn(&[u8]) -> bool) -> usize {
        let mut end = self.len();
        while start < end {
            let mid = start.midpoint(end);
            if before(self.key(mid)) {
                start = mid + 1;
            } else {
                end = mid;
            }
        }
        start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_the_table_is_empty_then_lookups_should_return_no_matches() {
        let offsets = [0_u32.to_le_bytes()];

        let table = StringTable::new(b"", &offsets);
        table.validate().unwrap();

        assert_eq!(table.get(0), None);
        assert_eq!(table.find(&LookupKey::new("a")), None);
        assert_eq!(table.prefix_range(&LookupKey::new("")), 0..0);
    }

    #[test]
    fn when_a_key_is_multibyte_then_lookup_should_borrow_the_original_bytes() {
        let blob = "\u{f8}re".as_bytes();
        let offsets = [0, 4].map(u32::to_le_bytes);

        let table = StringTable::new(blob, &offsets);
        table.validate().unwrap();

        assert_eq!(table.get(0).unwrap().as_ptr(), blob.as_ptr());
        assert_eq!(table.find(&LookupKey::new("\u{d8}re")), Some(0));
        assert_eq!(table.prefix_range(&LookupKey::new("\u{f8}")), 0..1);
    }

    #[test]
    fn when_keys_share_a_prefix_then_search_should_distinguish_exact_and_prefix_matches() {
        let offsets = [0, 1, 4, 8, 11].map(u32::to_le_bytes);

        let table = StringTable::new(b"acatcatsdog", &offsets);
        table.validate().unwrap();

        assert_eq!(table.get(2), Some("cats"));
        assert_eq!(table.get(4), None);
        assert_eq!(table.find(&LookupKey::new("cat")), Some(1));
        assert_eq!(table.find(&LookupKey::new("ca")), None);
        assert_eq!(table.prefix_range(&LookupKey::new("cat")), 1..3);
        assert_eq!(table.prefix_range(&LookupKey::new("cow")), 3..3);
        assert_eq!(table.prefix_range(&LookupKey::new("")), 0..4);
    }

    #[test]
    fn when_offsets_do_not_cover_the_blob_then_validation_should_reject_the_table() {
        let nonzero = [1, 2].map(u32::to_le_bytes);
        let short = [0, 1].map(u32::to_le_bytes);

        for offsets in [&[][..], &nonzero, &short] {
            let error = StringTable::new(b"ab", offsets).validate().unwrap_err();

            assert_eq!(error, StringTableError::InvalidOffsets);
        }
    }

    #[test]
    fn when_a_range_is_empty_reversed_or_out_of_bounds_then_validation_should_reject_it() {
        for end in [0, 1, u32::MAX] {
            let offsets = [0, 1, end].map(u32::to_le_bytes);

            let error = StringTable::new(b"ab", &offsets).validate().unwrap_err();

            assert_eq!(error, StringTableError::InvalidRange(1));
        }
    }

    #[test]
    fn when_bytes_or_boundaries_break_utf8_then_validation_should_reject_the_table() {
        let offsets = [0, 1, 2].map(u32::to_le_bytes);

        let invalid = StringTable::new(b"a\xff", &offsets).validate().unwrap_err();
        let split = StringTable::new("\u{f8}".as_bytes(), &offsets)
            .validate()
            .unwrap_err();

        assert!(matches!(invalid, StringTableError::InvalidUtf8(_)));
        assert_eq!(split, StringTableError::InvalidRange(0));
    }

    #[test]
    fn when_keys_are_not_normalized_and_strictly_ordered_then_validation_should_reject_them() {
        let offsets = [0, 1, 2].map(u32::to_le_bytes);

        for (blob, expected) in [
            (b"Ab", StringTableError::NotNormalized(0)),
            (b"aa", StringTableError::InvalidOrder(1)),
            (b"ba", StringTableError::InvalidOrder(1)),
        ] {
            let error = StringTable::new(blob, &offsets).validate().unwrap_err();

            assert_eq!(error, expected);
        }
    }
}
