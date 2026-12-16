use crate::framing::{ArtifactKind, DirectoryEntry, Layout, ReadError, SectionId};
use crate::{Sha256Digest, Source};
use sha2::{Digest, Sha256};

#[derive(Debug)]
pub struct Sections {
    bytes: Vec<u8>,
    layout: Layout,
    sources: Vec<Source>,
}

impl Sections {
    pub fn read(
        bytes: Vec<u8>,
        kind: ArtifactKind,
        lexicon_digest: Sha256Digest,
    ) -> Result<Self, ReadError> {
        let layout = Layout::read(&bytes, kind, lexicon_digest)?;
        let start = Layout::sources_start(kind)? as usize;
        let end = start + layout.header().sources_len as usize;
        let sources = Source::read(&bytes[start..end])?;
        Ok(Self {
            bytes,
            layout,
            sources,
        })
    }

    pub fn language(&self) -> &str {
        &self.layout.header().language
    }

    pub fn sources(&self) -> &[Source] {
        &self.sources
    }

    pub fn verify_digest(&self, expected: Option<Sha256Digest>) -> Result<Sha256Digest, ReadError> {
        let digest = Sha256::digest(&self.bytes).into();
        if expected.is_some_and(|hash| hash != digest) {
            return Err(ReadError::DigestMismatch);
        }
        Ok(digest)
    }

    pub fn get(&self, id: SectionId) -> Option<&[u8]> {
        Some(self.payload(self.entry(id)?))
    }

    pub fn record_count(&self, id: SectionId) -> u32 {
        self.entry(id).expect("validated section").count
    }

    pub fn records<const WIDTH: usize>(&self, id: SectionId) -> Option<&[[u8; WIDTH]]> {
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

    fn payload(&self, entry: &DirectoryEntry) -> &[u8] {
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

        let error = read_lexicon(bytes).unwrap_err();

        assert_eq!(error, ReadError::Layout(LayoutError::NonzeroLexiconDigest));
    }

    #[test]
    fn when_a_directory_is_cut_despite_a_matching_length_then_read_should_return_truncated() {
        let mut bytes = Fixtures::lexicon();
        bytes.truncate(111);
        bytes[16..20].copy_from_slice(&111_u32.to_le_bytes());

        let error = read_lexicon(bytes).unwrap_err();

        assert_eq!(error, ReadError::Truncated);
    }

    #[test]
    fn when_bytes_are_appended_then_read_should_reject_even_an_adjusted_length() {
        for declared in [144_u32, 145] {
            let mut bytes = Fixtures::lexicon();
            bytes.push(0);
            bytes[16..20].copy_from_slice(&declared.to_le_bytes());

            let error = read_lexicon(bytes).unwrap_err();

            assert_eq!(
                error,
                ReadError::LengthMismatch {
                    expected: 144,
                    actual: 145
                }
            );
        }
    }

    #[test]
    fn when_a_directory_entry_is_noncanonical_then_read_should_reject_it() {
        // Second entry: duplicate ID, overlap, misalignment, gap, or incorrect width.
        for (offset, value) in [(80, 1_u32), (84, 112), (84, 117), (84, 128), (92, 8)] {
            let mut bytes = Fixtures::lexicon();
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());

            let error = read_lexicon(bytes).unwrap_err();

            assert_eq!(
                error,
                ReadError::Layout(LayoutError::InvalidEntry { id: 2 })
            );
        }
    }

    #[test]
    fn when_the_element_product_overflows_then_read_should_reject_it_before_slicing() {
        let mut bytes = Fixtures::lexicon();
        bytes[88..92].copy_from_slice(&0x4000_0003_u32.to_le_bytes());

        let error = read_lexicon(bytes).unwrap_err();

        assert_eq!(error, ReadError::Layout(LayoutError::Overflow));
    }

    #[test]
    fn when_padding_is_nonzero_then_read_should_reject_it() {
        let mut bytes = Fixtures::lexicon();
        bytes[119] = 1;

        let error = read_lexicon(bytes).unwrap_err();

        assert_eq!(error, ReadError::InvalidPadding(2));
    }

    fn read_lexicon(bytes: Vec<u8>) -> Result<Sections, ReadError> {
        Sections::read(bytes, ArtifactKind::Lexicon, Header::NO_LEXICON_DIGEST)
    }
}
