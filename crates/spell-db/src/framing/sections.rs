use crate::Sha256Digest;
use crate::framing::{ArtifactKind, DirectoryEntry, Layout, ReadError, SectionId};

#[derive(Debug)]
pub struct Sections<'a> {
    bytes: &'a [u8],
    layout: Layout,
}

impl<'a> Sections<'a> {
    pub fn read(
        bytes: &'a [u8],
        kind: ArtifactKind,
        lexicon_digest: Sha256Digest,
    ) -> Result<Self, ReadError> {
        let layout = Layout::read(bytes, kind, lexicon_digest)?;
        Ok(Self { bytes, layout })
    }

    pub fn get(&self, id: SectionId) -> Option<&'a [u8]> {
        Some(self.payload(self.entry(id)?))
    }

    pub fn records<const WIDTH: usize>(&self, id: SectionId) -> Option<&'a [[u8; WIDTH]]> {
        let entry = self.entry(id)?;
        if entry.width as usize != WIDTH {
            return None;
        }
        let (records, _) = self.payload(entry).as_chunks::<WIDTH>();
        Some(records)
    }

    fn entry(&self, id: SectionId) -> Option<&DirectoryEntry> {
        self.layout.directory().get(id.checked_sub(1)? as usize)
    }

    fn payload(&self, entry: &DirectoryEntry) -> &'a [u8] {
        &self.bytes[entry.offset as usize..entry.end() as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::fixtures::Fixtures;
    use crate::framing::{Header, LayoutError};

    #[test]
    fn when_a_lexicon_has_a_nonzero_binding_then_read_should_reject_it() {
        let mut bytes = Fixtures::lexicon();
        bytes[24] = 1;

        let error = read_lexicon(&bytes).unwrap_err();

        assert_eq!(error, ReadError::Layout(LayoutError::NonzeroLexiconDigest));
    }

    #[test]
    fn when_a_directory_is_cut_despite_a_matching_length_then_read_should_return_truncated() {
        let mut bytes = Fixtures::lexicon();
        bytes.truncate(103);
        bytes[16..20].copy_from_slice(&103_u32.to_le_bytes());

        let error = read_lexicon(&bytes).unwrap_err();

        assert_eq!(error, ReadError::Truncated);
    }

    #[test]
    fn when_bytes_are_appended_then_read_should_reject_even_an_adjusted_length() {
        for declared in [136_u32, 137] {
            let mut bytes = Fixtures::lexicon();
            bytes.push(0);
            bytes[16..20].copy_from_slice(&declared.to_le_bytes());

            let error = read_lexicon(&bytes).unwrap_err();

            assert_eq!(
                error,
                ReadError::LengthMismatch {
                    expected: 136,
                    actual: 137
                }
            );
        }
    }

    #[test]
    fn when_a_directory_entry_is_noncanonical_then_read_should_reject_it() {
        // Second entry: duplicate ID, overlap, misalignment, gap, or incorrect width.
        for (offset, value) in [(72, 1_u32), (76, 104), (76, 109), (76, 120), (84, 8)] {
            let mut bytes = Fixtures::lexicon();
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());

            let error = read_lexicon(&bytes).unwrap_err();

            assert_eq!(
                error,
                ReadError::Layout(LayoutError::InvalidEntry { id: 2 })
            );
        }
    }

    #[test]
    fn when_the_element_product_overflows_then_read_should_reject_it_before_slicing() {
        let mut bytes = Fixtures::lexicon();
        bytes[80..84].copy_from_slice(&0x4000_0003_u32.to_le_bytes());

        let error = read_lexicon(&bytes).unwrap_err();

        assert_eq!(error, ReadError::Layout(LayoutError::Overflow));
    }

    #[test]
    fn when_padding_is_nonzero_then_read_should_reject_it() {
        let mut bytes = Fixtures::lexicon();
        bytes[111] = 1;

        let error = read_lexicon(&bytes).unwrap_err();

        assert_eq!(error, ReadError::InvalidPadding(2));
    }

    fn read_lexicon(bytes: &[u8]) -> Result<Sections<'_>, ReadError> {
        Sections::read(bytes, ArtifactKind::Lexicon, Header::NO_LEXICON_DIGEST)
    }
}
