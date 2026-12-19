use crate::Sha256Digest;
use crate::framing::{ArtifactKind, CompressedIndex, Header, ReadError, Sections};

#[derive(Debug)]
pub struct LexiconFrame {
    sections: Sections,
    digest: Sha256Digest,
}

impl LexiconFrame {
    pub fn open(bytes: Vec<u8>, expected: Option<Sha256Digest>) -> Result<Self, ReadError> {
        let index = CompressedIndex::new(&bytes)?;
        let digest = index.verify_digest(expected)?;
        let sections = Sections::read(
            index.decode()?,
            ArtifactKind::Lexicon,
            Header::NO_LEXICON_DIGEST,
        )?;
        Ok(Self { sections, digest })
    }

    pub fn sections(&self) -> &Sections {
        &self.sections
    }

    pub fn digest(&self) -> Sha256Digest {
        self.digest
    }

    pub fn open_correction(
        &self,
        bytes: Vec<u8>,
        expected: Option<Sha256Digest>,
    ) -> Result<Sections, ReadError> {
        self.open_index(bytes, ArtifactKind::Correction, expected)
    }

    pub fn open_completion(
        &self,
        bytes: Vec<u8>,
        expected: Option<Sha256Digest>,
    ) -> Result<Sections, ReadError> {
        self.open_index(bytes, ArtifactKind::Completion, expected)
    }

    fn open_index(
        &self,
        bytes: Vec<u8>,
        kind: ArtifactKind,
        expected: Option<Sha256Digest>,
    ) -> Result<Sections, ReadError> {
        let index = CompressedIndex::new(&bytes)?;
        if expected.is_some() {
            index.verify_digest(expected)?;
        }
        let sections = Sections::read(index.decode()?, kind, self.digest)?;
        if sections.language() != self.sections.language() {
            return Err(ReadError::LanguageMismatch);
        }
        Ok(sections)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::fixtures::Fixtures;

    #[test]
    fn when_opening_a_lexicon_then_sections_should_reuse_the_decoded_allocation() {
        let bytes = Fixtures::lexicon();

        let frame = LexiconFrame::open(bytes, Some(Fixtures::LEXICON_DIGEST)).unwrap();
        let counts = frame.sections().records::<4>(3).unwrap();
        let packed = frame.sections().packed_bytes();

        assert_eq!(frame.digest, Fixtures::LEXICON_DIGEST);
        assert_eq!(frame.sections().get(1), Some(b"acat".as_slice()));
        assert_eq!(packed, Fixtures::packed_lexicon());
        assert_eq!(
            frame.sections().get(2).unwrap().as_ptr(),
            packed[120..132].as_ptr()
        );
        assert_eq!(counts.as_flattened().as_ptr(), packed[136..144].as_ptr());
        assert_eq!(frame.sections().records::<8>(3), None);
        assert_eq!(frame.sections().get(0), None);
        assert_eq!(frame.sections().get(4), None);
    }

    #[test]
    fn when_opening_correction_then_empty_sections_should_be_present() {
        let lexicon = Fixtures::lexicon();
        let frame = LexiconFrame::open(lexicon, None).unwrap();
        let bytes = Fixtures::correction();

        let sections = frame
            .open_correction(bytes, Some(Fixtures::CORRECTION_DIGEST))
            .unwrap();

        assert_eq!(sections.records::<16>(1), Some([].as_slice()));
        assert_eq!(sections.records::<4>(1), None);
        assert_eq!(
            sections.get(3).unwrap().as_ptr(),
            sections.packed_bytes()[208..224].as_ptr()
        );
        assert_eq!(sections.get(9), Some([].as_slice()));
    }

    #[test]
    fn when_opening_completion_then_sections_should_reuse_the_decoded_allocation() {
        let bytes = Fixtures::completion();

        let sections = {
            let lexicon = Fixtures::lexicon();
            let frame = LexiconFrame::open(lexicon, None).unwrap();
            frame
                .open_completion(bytes, Some(Fixtures::COMPLETION_DIGEST))
                .unwrap()
        };

        assert_eq!(sections.get(1), Some(b"of".as_slice()));
        assert_eq!(
            sections.get(4).unwrap().as_ptr(),
            sections.packed_bytes()[160..168].as_ptr()
        );
    }

    #[test]
    fn when_only_a_unigram_count_changes_then_both_indexes_should_be_rejected() {
        let mut lexicon = Fixtures::packed_lexicon();
        lexicon[140] = 8;
        let frame = LexiconFrame::open(Fixtures::encode(&lexicon), None).unwrap();

        let correction = frame
            .open_correction(Fixtures::correction(), None)
            .unwrap_err();
        let completion = frame
            .open_completion(Fixtures::completion(), None)
            .unwrap_err();

        assert_eq!(correction, ReadError::LexiconMismatch);
        assert_eq!(completion, ReadError::LexiconMismatch);
    }

    #[test]
    fn when_only_an_index_payload_changes_then_its_file_digest_should_detect_it() {
        let lexicon = Fixtures::lexicon();
        let frame = LexiconFrame::open(lexicon, None).unwrap();
        let mut completion = Fixtures::decode(&Fixtures::completion());
        // Change the continuation count while preserving the directory and lexicon binding.
        completion[164..168].copy_from_slice(&6_u32.to_le_bytes());
        let completion = Fixtures::encode(&completion);

        let bound = frame.open_completion(completion.clone(), None);
        let verified = frame.open_completion(completion, Some(Fixtures::COMPLETION_DIGEST));

        assert!(bound.is_ok());
        assert_eq!(verified.unwrap_err(), ReadError::DigestMismatch);
    }

    #[test]
    fn when_the_expected_file_hash_differs_then_open_should_reject_each_kind() {
        let lexicon = Fixtures::lexicon();
        let frame = LexiconFrame::open(lexicon, None).unwrap();
        let wrong = Some([0; 32]);

        let lexicon_error = LexiconFrame::open(Fixtures::lexicon(), wrong).unwrap_err();
        let correction = frame
            .open_correction(Fixtures::correction(), wrong)
            .unwrap_err();
        let completion = frame
            .open_completion(Fixtures::completion(), wrong)
            .unwrap_err();

        assert_eq!(lexicon_error, ReadError::DigestMismatch);
        assert_eq!(correction, ReadError::DigestMismatch);
        assert_eq!(completion, ReadError::DigestMismatch);
    }

    #[test]
    fn when_index_kinds_are_swapped_then_open_should_reject_them() {
        let lexicon = Fixtures::lexicon();
        let frame = LexiconFrame::open(lexicon, None).unwrap();

        let error = frame
            .open_completion(Fixtures::correction(), None)
            .unwrap_err();

        assert_eq!(
            error,
            ReadError::UnexpectedKind {
                expected: ArtifactKind::Completion,
                actual: 2
            }
        );
    }

    #[test]
    fn when_truncated_at_any_byte_then_open_should_return_an_error() {
        let lexicon = Fixtures::lexicon();
        let correction = Fixtures::correction();
        let completion = Fixtures::completion();
        let frame = LexiconFrame::open(lexicon.clone(), None).unwrap();

        for end in 0..lexicon.len() {
            assert!(LexiconFrame::open(lexicon[..end].to_vec(), None).is_err());
        }
        for end in 0..correction.len() {
            assert!(
                frame
                    .open_correction(correction[..end].to_vec(), None)
                    .is_err()
            );
        }
        for end in 0..completion.len() {
            assert!(
                frame
                    .open_completion(completion[..end].to_vec(), None)
                    .is_err()
            );
        }
    }
}
