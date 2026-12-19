use crate::framing::{ByteReader, LayoutError, ReadError};

pub type SectionId = u32;

#[derive(Debug, PartialEq, Eq)]
pub struct DirectoryEntry {
    pub id: SectionId,
    pub offset: u32,
    pub count: u32,
    pub width: u32,
    end: u32,
}

impl DirectoryEntry {
    pub const SIZE: u32 = 16;

    pub fn new(
        id: SectionId,
        width: u32,
        count: u32,
        previous_end: u32,
    ) -> Result<Self, LayoutError> {
        let offset = previous_end
            .checked_next_multiple_of(8)
            .ok_or(LayoutError::Overflow)?;
        let length = count.checked_mul(width).ok_or(LayoutError::Overflow)?;
        let end = offset.checked_add(length).ok_or(LayoutError::Overflow)?;
        Ok(Self {
            id,
            offset,
            count,
            width,
            end,
        })
    }

    pub fn read(
        reader: &mut ByteReader,
        id: SectionId,
        width: u32,
        previous_end: u32,
    ) -> Result<Self, ReadError> {
        let stored_id = reader.read_u32()?;
        let stored_offset = reader.read_u32()?;
        let count = reader.read_u32()?;
        let stored_width = reader.read_u32()?;
        let entry = Self::new(id, width, count, previous_end)?;
        if stored_id != id || stored_offset != entry.offset || stored_width != width {
            return Err(LayoutError::InvalidEntry { id }.into());
        }
        Ok(entry)
    }

    pub fn end(&self) -> u32 {
        self.end
    }

    #[cfg(feature = "writer")]
    pub fn write_to(&self, bytes: &mut Vec<u8>) {
        bytes.extend(self.id.to_le_bytes());
        bytes.extend(self.offset.to_le_bytes());
        bytes.extend(self.count.to_le_bytes());
        bytes.extend(self.width.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::fixtures::Fixtures;

    #[test]
    fn when_a_directory_entry_matches_then_read_should_return_the_checked_entry() {
        let bytes = Fixtures::packed_lexicon();
        let mut reader = ByteReader::new(&bytes[80..96]);

        let entry = DirectoryEntry::read(&mut reader, 2, 4, 116).unwrap();

        assert_eq!(entry.offset, 120);
        assert_eq!(entry.end(), 132);
    }

    #[test]
    fn when_a_directory_width_is_wrong_then_read_should_reject_the_entry() {
        let mut bytes = Fixtures::packed_lexicon();
        bytes[92] = 8;
        let mut reader = ByteReader::new(&bytes[80..96]);

        let result = DirectoryEntry::read(&mut reader, 2, 4, 116);

        assert_eq!(
            result,
            Err(ReadError::Layout(LayoutError::InvalidEntry { id: 2 }))
        );
    }
}
