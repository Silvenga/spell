use crate::BuildError;
use crate::strings::StringOffset;
use spell_text::LookupKey;

pub struct StringTableBuilder {
    blob: Vec<u8>,
    offsets: Vec<StringOffset>,
}

impl StringTableBuilder {
    // The offsets section must fit N + 1 little-endian u32 values.
    pub const MAX_KEYS: usize = u32::MAX as usize / size_of::<StringOffset>() - 1;

    pub fn build<'a>(
        keys: impl ExactSizeIterator<Item = &'a LookupKey>,
    ) -> Result<Self, BuildError> {
        if keys.len() > Self::MAX_KEYS {
            return Err(BuildError::StringTableOverflow);
        }

        let mut offsets = Vec::new();
        offsets.try_reserve_exact(keys.len() + 1)?;
        offsets.push(0_u32.to_le_bytes());
        let mut blob = Vec::new();
        let mut previous = "";
        for (index, key) in keys.enumerate() {
            let key = key.as_str();
            if key.is_empty() {
                return Err(BuildError::EmptyKey(index));
            }
            if key == previous {
                return Err(BuildError::DuplicateKey(index));
            }
            if key < previous {
                return Err(BuildError::UnsortedKey(index));
            }

            let end = blob
                .len()
                .checked_add(key.len())
                .and_then(|len| u32::try_from(len).ok())
                .ok_or(BuildError::StringTableOverflow)?;
            blob.try_reserve(key.len())?;
            blob.extend_from_slice(key.as_bytes());
            offsets.push(end.to_le_bytes());
            previous = key;
        }
        Ok(Self { blob, offsets })
    }

    pub fn blob(&self) -> &[u8] {
        &self.blob
    }

    pub fn offsets(&self) -> &[StringOffset] {
        &self.offsets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_keys_are_out_of_order_then_build_should_reject_them() {
        let keys = [LookupKey::new("cat"), LookupKey::new("a")];

        let result = StringTableBuilder::build(keys.iter());

        assert_eq!(result.err(), Some(BuildError::UnsortedKey(1)));
    }
}
