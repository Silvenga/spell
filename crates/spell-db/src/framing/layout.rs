use crate::Sha256Digest;
use crate::framing::{ArtifactKind, ByteReader, DirectoryEntry, Header, LayoutError, ReadError};

#[derive(Debug, PartialEq, Eq)]
pub struct Layout {
    header: Header,
    directory: Vec<DirectoryEntry>,
}

impl Layout {
    #[cfg(any(test, feature = "writer"))]
    pub fn new(
        kind: ArtifactKind,
        lexicon_digest: Sha256Digest,
        counts: &[usize],
        language: &str,
        sources_len: u32,
    ) -> Result<Self, LayoutError> {
        let widths = kind.widths_for(counts.len())?;
        let mut end = Self::sources_start(counts.len())?
            .checked_add(sources_len)
            .ok_or(LayoutError::Overflow)?;
        let mut directory = Vec::with_capacity(widths.len());
        for ((&count, &width), id) in counts.iter().zip(widths).zip(1..) {
            let count = u32::try_from(count).map_err(|_| LayoutError::Overflow)?;
            let entry = DirectoryEntry::new(id, width, count, end)?;
            end = entry.end();
            directory.push(entry);
        }
        let header = Header::new(
            kind,
            lexicon_digest,
            counts.len(),
            end,
            language,
            sources_len,
        )?;
        Ok(Self { header, directory })
    }

    pub fn read(
        bytes: &[u8],
        kind: ArtifactKind,
        lexicon_digest: Sha256Digest,
    ) -> Result<Self, ReadError> {
        let mut reader = ByteReader::new(bytes);
        let header = Header::read(&mut reader, kind, lexicon_digest)?;
        let widths = kind.widths_for(header.section_count as usize)?;
        let mut end = Self::sources_start(widths.len())?
            .checked_add(header.sources_len)
            .ok_or(LayoutError::Overflow)?;
        let mut directory = Vec::with_capacity(widths.len());
        for (&width, id) in widths.iter().zip(1..) {
            let entry = DirectoryEntry::read(&mut reader, id, width, end)?;
            let padding = bytes
                .get(end as usize..entry.offset as usize)
                .ok_or(ReadError::Truncated)?;
            if padding.iter().any(|&byte| byte != 0) {
                return Err(ReadError::InvalidPadding(id));
            }
            end = entry.end();
            directory.push(entry);
        }
        if end != header.file_len {
            return Err(ReadError::LengthMismatch {
                expected: end,
                actual: bytes.len(),
            });
        }
        Ok(Self { header, directory })
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn directory(&self) -> &[DirectoryEntry] {
        &self.directory
    }

    pub fn sources_start(section_count: usize) -> Result<u32, LayoutError> {
        let section_count = u32::try_from(section_count).map_err(|_| LayoutError::Overflow)?;
        let directory_len = section_count
            .checked_mul(DirectoryEntry::SIZE)
            .ok_or(LayoutError::Overflow)?;
        Header::SIZE
            .checked_add(directory_len)
            .ok_or(LayoutError::Overflow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::SectionId;

    #[test]
    fn when_laying_out_a_lexicon_then_sections_should_start_on_eight_byte_boundaries() {
        let counts = [4, 3, 2];

        let layout = Layout::new(
            ArtifactKind::Lexicon,
            Header::NO_LEXICON_DIGEST,
            &counts,
            "und",
            0,
        )
        .unwrap();

        assert_eq!(
            layout.header(),
            &Header {
                kind: ArtifactKind::Lexicon,
                file_len: 144,
                language: "und".into(),
                sources_len: 0,
                section_count: 3,
                lexicon_digest: [0; 32],
            }
        );
        assert_eq!(
            entries(&layout),
            [(1, 112, 4, 1), (2, 120, 3, 4), (3, 136, 2, 4)]
        );
    }

    #[test]
    fn when_correction_tables_are_empty_then_the_directory_should_retain_all_nine_entries() {
        let counts = [0, 0, 0, 0, 0, 0, 1, 1, 0];

        let layout = Layout::new(ArtifactKind::Correction, [7; 32], &counts, "und", 0).unwrap();

        assert_eq!(layout.header().file_len, 224);
        assert_eq!(layout.header().lexicon_digest, [7; 32]);
        assert_eq!(
            entries(&layout),
            [
                (1, 208, 0, 16),
                (2, 208, 0, 4),
                (3, 208, 0, 8),
                (4, 208, 0, 8),
                (5, 208, 0, 4),
                (6, 208, 0, 1),
                (7, 208, 1, 4),
                (8, 216, 1, 4),
                (9, 224, 0, 4),
            ]
        );
    }

    #[test]
    fn when_laying_out_completion_then_contexts_should_have_twelve_byte_records() {
        let counts = [2, 2, 1, 3];

        let layout = Layout::new(ArtifactKind::Completion, [9; 32], &counts, "und", 0).unwrap();

        assert_eq!(layout.header().file_len, 184);
        assert_eq!(
            entries(&layout),
            [
                (1, 128, 2, 1),
                (2, 136, 2, 4),
                (3, 144, 1, 12),
                (4, 160, 3, 8)
            ]
        );
    }

    #[test]
    fn when_the_last_section_ends_unaligned_then_the_file_should_end_without_padding() {
        let counts = [1, 2, 1];

        let layout = Layout::new(
            ArtifactKind::Lexicon,
            Header::NO_LEXICON_DIGEST,
            &counts,
            "und",
            0,
        )
        .unwrap();

        assert_eq!(layout.header().file_len, 132);
    }

    #[test]
    fn when_a_lexicon_has_a_digest_then_construction_should_fail() {
        let result = Layout::new(ArtifactKind::Lexicon, [1; 32], &[0, 1, 0], "und", 0);

        assert_eq!(result, Err(LayoutError::NonzeroLexiconDigest));
    }

    #[test]
    fn when_sections_are_missing_or_extra_then_construction_should_fail() {
        let kind = ArtifactKind::Lexicon;

        for actual in [2, 4] {
            let result = Layout::new(kind, Header::NO_LEXICON_DIGEST, &vec![0; actual], "und", 0);

            assert_eq!(
                result,
                Err(LayoutError::SectionCount {
                    kind,
                    expected: 3,
                    actual
                })
            );
        }
    }

    #[test]
    fn when_a_product_end_or_alignment_overflows_then_construction_should_fail() {
        let max = u32::MAX as usize;
        let product_overflow = [0, max / 4 + 1, 0];
        let end_overflow = [max, 0, 0];
        let alignment_overflow = [max - 112, 0, 0];

        for counts in [product_overflow, end_overflow, alignment_overflow] {
            let result = Layout::new(
                ArtifactKind::Lexicon,
                Header::NO_LEXICON_DIGEST,
                &counts,
                "und",
                0,
            );

            assert_eq!(result, Err(LayoutError::Overflow));
        }
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn when_a_count_exceeds_u32_then_construction_should_reject_narrowing() {
        let counts = [u32::MAX as usize + 1, 0, 0];

        let result = Layout::new(
            ArtifactKind::Lexicon,
            Header::NO_LEXICON_DIGEST,
            &counts,
            "und",
            0,
        );

        assert_eq!(result, Err(LayoutError::Overflow));
    }

    #[test]
    fn when_a_file_exceeds_two_gib_then_construction_should_respect_the_host_slice_limit() {
        let counts = [0, 0, 1 << 29];

        let result = Layout::new(
            ArtifactKind::Lexicon,
            Header::NO_LEXICON_DIGEST,
            &counts,
            "und",
            0,
        );

        #[cfg(target_pointer_width = "64")]
        assert_eq!(result.unwrap().header().file_len, 2_147_483_760);
        #[cfg(target_pointer_width = "32")]
        assert_eq!(result, Err(LayoutError::Unaddressable(2_147_483_760)));
    }

    fn entries(layout: &Layout) -> Vec<(SectionId, u32, u32, u32)> {
        layout
            .directory()
            .iter()
            .map(|entry| (entry.id, entry.offset, entry.count, entry.width))
            .collect()
    }
}
