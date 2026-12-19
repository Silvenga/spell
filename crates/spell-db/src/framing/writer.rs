use crate::framing::{ArtifactKind, CompressedIndex, Header, Layout, LexiconFrame, WriteError};
use crate::{LayoutError, Sha256Digest, Source};

pub struct Writer;

impl Writer {
    // Builders supply little-endian payloads in section ID order, without padding.
    pub fn lexicon(
        sections: &[&[u8]],
        language: &str,
        sources: &[Source],
    ) -> Result<Vec<u8>, WriteError> {
        Self::write(
            ArtifactKind::Lexicon,
            Header::NO_LEXICON_DIGEST,
            sections,
            language,
            sources,
        )
    }

    pub fn correction(
        lexicon: &LexiconFrame,
        sections: &[&[u8]],
        sources: &[Source],
    ) -> Result<Vec<u8>, WriteError> {
        Self::write(
            ArtifactKind::Correction,
            lexicon.digest(),
            sections,
            lexicon.sections().language(),
            sources,
        )
    }

    pub fn completion(
        lexicon: &LexiconFrame,
        sections: &[&[u8]],
        sources: &[Source],
    ) -> Result<Vec<u8>, WriteError> {
        Self::write(
            ArtifactKind::Completion,
            lexicon.digest(),
            sections,
            lexicon.sections().language(),
            sources,
        )
    }

    fn write(
        kind: ArtifactKind,
        lexicon_digest: Sha256Digest,
        sections: &[&[u8]],
        language: &str,
        sources: &[Source],
    ) -> Result<Vec<u8>, WriteError> {
        let widths = kind.widths_for(sections.len())?;
        let mut counts = Vec::with_capacity(widths.len());
        for ((section, &width), id) in sections.iter().zip(widths).zip(1..) {
            let length = section.len();
            if !length.is_multiple_of(width as usize) {
                return Err(WriteError::PartialElement { id, length, width });
            }
            counts.push(length / width as usize);
        }

        let metadata = Source::encode(sources)?;
        let length = u32::try_from(metadata.len()).map_err(|_| LayoutError::Overflow)?;
        let layout = Layout::new(kind, lexicon_digest, &counts, language, length)?;
        if layout.header().file_len as usize > CompressedIndex::LIMIT {
            return Err(WriteError::TooLarge);
        }
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(layout.header().file_len as usize)?;
        layout.header().write_to(&mut bytes);
        for entry in layout.directory() {
            entry.write_to(&mut bytes);
        }
        bytes.extend_from_slice(metadata.as_bytes());
        for (entry, section) in layout.directory().iter().zip(sections) {
            bytes.resize(entry.offset as usize, 0);
            bytes.extend_from_slice(section);
        }
        CompressedIndex::encode(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::fixtures::Fixtures;
    use crate::framing::{LayoutError, ReadError, SectionId, Sections};

    #[test]
    fn when_writing_sources_then_each_artifact_should_retain_its_own_records() {
        let sources = [Source {
            name: "Dictionary".into(),
            purpose: "Inventory".into(),
            version: "1".into(),
            url: "https://example.com/words".into(),
            attribution: "Authors".into(),
            license: "Permission".into(),
            license_url: "https://example.com/license".into(),
            revisions: vec![
                "https://example.com/1".into(),
                "https://example.com/2".into(),
            ],
        }];
        let inventory = Writer::lexicon(&[&[], &[0; 4], &[]], "en", &sources).unwrap();
        let frame = LexiconFrame::open(inventory.clone(), None).unwrap();
        let mut index_sources = sources;
        index_sources[0].name = "Phrases".into();
        let bytes = Writer::completion(&frame, &[&[], &[0; 4], &[], &[]], &index_sources).unwrap();

        let index = frame.open_completion(bytes.clone(), None).unwrap();

        assert_eq!(frame.sections().language(), "en");
        assert_eq!(frame.sections().sources()[0].name, "Dictionary");
        assert_eq!(index.language(), "en");
        assert_eq!(index.sources(), index_sources);
        let mut bytes = Fixtures::decode(&bytes);
        bytes[56..58].copy_from_slice(b"fr");
        assert_eq!(
            frame
                .open_completion(Fixtures::encode(&bytes), None)
                .unwrap_err(),
            ReadError::LanguageMismatch
        );
        for invalid in [0xff, b'\t', b'\n', 0] {
            let mut malformed = Fixtures::decode(&inventory);
            malformed[112] = invalid;
            assert_eq!(
                LexiconFrame::open(Fixtures::encode(&malformed), None).unwrap_err(),
                ReadError::Layout(LayoutError::InvalidSources)
            );
        }
    }

    #[test]
    fn when_rebuilding_from_borrowed_sections_then_all_three_files_should_match_exactly() {
        let frame = LexiconFrame::open(Fixtures::lexicon(), None).unwrap();
        let correction_sections = frame.open_correction(Fixtures::correction(), None).unwrap();
        let completion_sections = frame.open_completion(Fixtures::completion(), None).unwrap();

        let rebuilt = Writer::lexicon(&payloads(frame.sections(), 3), "und", &[]).unwrap();
        assert_eq!(rebuilt, Fixtures::lexicon());
        let rebuilt_frame = LexiconFrame::open(rebuilt, None).unwrap();
        let rebuilt_correction =
            Writer::correction(&rebuilt_frame, &payloads(&correction_sections, 9), &[]).unwrap();
        let rebuilt_completion =
            Writer::completion(&rebuilt_frame, &payloads(&completion_sections, 4), &[]).unwrap();

        assert_eq!(rebuilt_correction, Fixtures::correction());
        assert_eq!(rebuilt_completion, Fixtures::completion());
    }

    #[test]
    fn when_writing_the_lexicon_then_rebuilds_should_match_the_reference_bytes() {
        let offsets = little_endian(&[0, 1, 4]);
        let counts = little_endian(&[3, 7]);
        let sections: &[&[u8]] = &[b"acat", &offsets, &counts];

        let bytes = Writer::lexicon(sections, "und", &[]).unwrap();
        let rebuilt = Writer::lexicon(sections, "und", &[]).unwrap();

        assert_eq!(bytes, Fixtures::lexicon());
        assert_eq!(rebuilt, bytes);
        let lexicon = LexiconFrame::open(bytes, Some(Fixtures::LEXICON_DIGEST)).unwrap();
        assert_eq!(lexicon.sections().get(3), Some(counts.as_slice()));
    }

    #[test]
    fn when_writing_empty_postings_then_correction_rebuilds_should_match_the_reference_bytes() {
        let bytes = Fixtures::lexicon();
        let lexicon = LexiconFrame::open(bytes, None).unwrap();
        let absent_codes = [0; 16];
        let empty_offsets = 0_u32.to_le_bytes();
        let sections: &[&[u8]] = &[
            &[],
            &[],
            &absent_codes,
            &[],
            &[],
            &[],
            &empty_offsets,
            &empty_offsets,
            &[],
        ];

        let correction = Writer::correction(&lexicon, sections, &[]).unwrap();
        let rebuilt = Writer::correction(&lexicon, sections, &[]).unwrap();

        assert_eq!(correction, Fixtures::correction());
        assert_eq!(rebuilt, correction);
        let loaded = lexicon
            .open_correction(correction, Some(Fixtures::CORRECTION_DIGEST))
            .unwrap();
        assert_eq!(loaded.get(9), Some([].as_slice()));
    }

    #[test]
    fn when_writing_a_context_then_completion_rebuilds_should_match_the_reference_bytes() {
        let bytes = Fixtures::lexicon();
        let lexicon = LexiconFrame::open(bytes, None).unwrap();
        let offsets = little_endian(&[0, 2]);
        let context = little_endian(&[0, 1, 0]);
        let continuation = little_endian(&[1, 5]);
        let sections: &[&[u8]] = &[b"of", &offsets, &context, &continuation];

        let completion = Writer::completion(&lexicon, sections, &[]).unwrap();
        let rebuilt = Writer::completion(&lexicon, sections, &[]).unwrap();

        assert_eq!(completion, Fixtures::completion());
        assert_eq!(rebuilt, completion);
        let loaded = lexicon
            .open_completion(completion, Some(Fixtures::COMPLETION_DIGEST))
            .unwrap();
        assert_eq!(loaded.get(4), Some(continuation.as_slice()));
    }

    #[test]
    fn when_the_lexicon_changes_then_indexes_should_bind_to_the_new_digest() {
        let original = Fixtures::lexicon();
        let mut changed = Fixtures::packed_lexicon();
        changed[140] = 8;
        let lexicon = LexiconFrame::open(Fixtures::encode(&changed), None).unwrap();
        let old = LexiconFrame::open(original, None).unwrap();
        let sections: &[&[u8]] = &[&[], &[0; 4], &[], &[]];

        let completion = Writer::completion(&lexicon, sections, &[]).unwrap();

        assert!(lexicon.open_completion(completion.clone(), None).is_ok());
        assert!(old.open_completion(completion, None).is_err());
    }

    #[test]
    fn when_sections_are_missing_or_extra_then_the_writer_should_reject_them() {
        for actual in [2, 4] {
            let sections = vec![&[][..]; actual];

            let result = Writer::lexicon(&sections, "und", &[]);

            assert_eq!(
                result,
                Err(WriteError::Layout(LayoutError::SectionCount {
                    kind: ArtifactKind::Lexicon,
                    expected: 3,
                    actual,
                }))
            );
        }
    }

    #[test]
    fn when_a_section_ends_mid_record_then_the_writer_should_reject_it() {
        let bytes = Fixtures::lexicon();
        let lexicon = LexiconFrame::open(bytes, None).unwrap();
        let sections: &[&[u8]] = &[b"of", &[0; 8], &[0; 11], &[0; 8]];

        let result = Writer::completion(&lexicon, sections, &[]);

        assert_eq!(
            result,
            Err(WriteError::PartialElement {
                id: 3,
                length: 11,
                width: 12
            })
        );
    }

    fn payloads(sections: &Sections, last_id: SectionId) -> Vec<&[u8]> {
        (1..=last_id).map(|id| sections.get(id).unwrap()).collect()
    }

    fn little_endian(values: &[u32]) -> Vec<u8> {
        values.iter().copied().flat_map(u32::to_le_bytes).collect()
    }
}
