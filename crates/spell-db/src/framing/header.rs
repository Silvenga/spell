use crate::framing::{ArtifactKind, ByteReader, LayoutError, ReadError};

pub type Sha256Digest = [u8; 32];

#[derive(Debug, PartialEq, Eq)]
pub struct Header {
    pub kind: ArtifactKind,
    pub file_len: u32,
    pub section_count: u32,
    pub lexicon_digest: Sha256Digest,
}

impl Header {
    pub const MAGIC: [u8; 8] = *b"SPELLIDX";
    pub const VERSION: u32 = 1;
    pub const SIZE: u32 = 56;
    pub const NO_LEXICON_DIGEST: Sha256Digest = [0; 32];

    pub fn new(
        kind: ArtifactKind,
        lexicon_digest: Sha256Digest,
        section_count: usize,
        file_len: u32,
    ) -> Result<Self, LayoutError> {
        kind.widths_for(section_count)?;
        if kind == ArtifactKind::Lexicon && lexicon_digest != Self::NO_LEXICON_DIGEST {
            return Err(LayoutError::NonzeroLexiconDigest);
        }
        if isize::try_from(file_len).is_err() {
            return Err(LayoutError::Unaddressable(file_len));
        }
        Ok(Self {
            kind,
            file_len,
            section_count: u32::try_from(section_count).map_err(|_| LayoutError::Overflow)?,
            lexicon_digest,
        })
    }

    pub fn read(
        reader: &mut ByteReader,
        kind: ArtifactKind,
        expected_digest: Sha256Digest,
    ) -> Result<Self, ReadError> {
        let actual_len = reader.remaining_len();
        if reader.read_array()? != Self::MAGIC {
            return Err(ReadError::InvalidMagic);
        }
        let version = reader.read_u32()?;
        if version != Self::VERSION {
            return Err(ReadError::UnsupportedVersion(version));
        }
        let actual = reader.read_u32()?;
        if actual != kind as u32 {
            return Err(ReadError::UnexpectedKind {
                expected: kind,
                actual,
            });
        }
        let file_len = reader.read_u32()?;
        let section_count = reader.read_u32()?;
        let lexicon_digest = reader.read_array()?;
        let header = Self::new(kind, lexicon_digest, section_count as usize, file_len)?;
        if file_len as usize != actual_len {
            return Err(ReadError::LengthMismatch {
                expected: file_len,
                actual: actual_len,
            });
        }
        if lexicon_digest != expected_digest {
            return Err(ReadError::LexiconMismatch);
        }
        Ok(header)
    }

    #[cfg(feature = "writer")]
    pub fn write_to(&self, bytes: &mut Vec<u8>) {
        bytes.extend(Self::MAGIC);
        bytes.extend(Self::VERSION.to_le_bytes());
        bytes.extend((self.kind as u32).to_le_bytes());
        bytes.extend(self.file_len.to_le_bytes());
        bytes.extend(self.section_count.to_le_bytes());
        bytes.extend(self.lexicon_digest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::fixtures::Fixtures;

    #[test]
    fn when_using_v1_then_header_identifiers_should_match_the_contract() {
        assert_eq!(Header::MAGIC, *b"SPELLIDX");
        assert_eq!(Header::VERSION, 1);
    }

    #[test]
    fn when_magic_is_wrong_then_read_should_reject_the_header() {
        let mut bytes = Fixtures::lexicon();
        bytes[0] = 0;

        let result = read_lexicon_header(&bytes);

        assert_eq!(result, Err(ReadError::InvalidMagic));
    }

    #[test]
    fn when_version_is_two_then_read_should_reject_the_header() {
        let mut bytes = Fixtures::lexicon();
        bytes[8] = 2;

        let result = read_lexicon_header(&bytes);

        assert_eq!(result, Err(ReadError::UnsupportedVersion(2)));
    }

    #[test]
    fn when_the_section_count_is_invalid_then_read_should_fail_before_the_directory() {
        let mut bytes = Fixtures::lexicon();
        bytes[20..24].copy_from_slice(&u32::MAX.to_le_bytes());

        let result = read_lexicon_header(&bytes[..56]);

        assert_eq!(
            result,
            Err(ReadError::Layout(LayoutError::SectionCount {
                kind: ArtifactKind::Lexicon,
                expected: 3,
                actual: u32::MAX as usize,
            }))
        );
    }

    #[test]
    fn when_the_file_length_is_wrong_then_read_should_reject_the_header() {
        let bytes = Fixtures::lexicon();

        let result = read_lexicon_header(&bytes[..135]);

        assert_eq!(
            result,
            Err(ReadError::LengthMismatch {
                expected: 136,
                actual: 135
            })
        );
    }

    fn read_lexicon_header(bytes: &[u8]) -> Result<Header, ReadError> {
        Header::read(
            &mut ByteReader::new(bytes),
            ArtifactKind::Lexicon,
            Header::NO_LEXICON_DIGEST,
        )
    }
}
