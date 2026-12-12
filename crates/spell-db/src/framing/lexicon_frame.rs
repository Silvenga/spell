use crate::Sha256Digest;
use crate::framing::{ArtifactKind, Header, ReadError, Sections};
use sha2::{Digest, Sha256};

#[derive(Debug)]
pub struct LexiconFrame<'a> {
    sections: Sections<'a>,
    digest: Sha256Digest,
}

impl<'a> LexiconFrame<'a> {
    pub fn open(bytes: &'a [u8], expected: Option<Sha256Digest>) -> Result<Self, ReadError> {
        let sections = Sections::read(bytes, ArtifactKind::Lexicon, Header::NO_LEXICON_DIGEST)?;
        let digest = Self::verify_digest(bytes, expected)?;
        Ok(Self { sections, digest })
    }

    pub fn sections(&self) -> &Sections<'a> {
        &self.sections
    }

    pub fn digest(&self) -> Sha256Digest {
        self.digest
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "Used by spell-b6z.9"))]
    pub fn open_correction<'index>(
        &self,
        bytes: &'index [u8],
        expected: Option<Sha256Digest>,
    ) -> Result<Sections<'index>, ReadError> {
        self.open_index(bytes, ArtifactKind::Correction, expected)
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "Used by spell-b6z.10"))]
    pub fn open_completion<'index>(
        &self,
        bytes: &'index [u8],
        expected: Option<Sha256Digest>,
    ) -> Result<Sections<'index>, ReadError> {
        self.open_index(bytes, ArtifactKind::Completion, expected)
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "Used by spell-b6z.9"))]
    fn open_index<'index>(
        &self,
        bytes: &'index [u8],
        kind: ArtifactKind,
        expected: Option<Sha256Digest>,
    ) -> Result<Sections<'index>, ReadError> {
        let sections = Sections::read(bytes, kind, self.digest)?;
        if expected.is_some() {
            Self::verify_digest(bytes, expected)?;
        }
        Ok(sections)
    }

    fn verify_digest(
        bytes: &[u8],
        expected: Option<Sha256Digest>,
    ) -> Result<Sha256Digest, ReadError> {
        let digest = Sha256::digest(bytes).into();
        if expected.is_some_and(|hash| hash != digest) {
            return Err(ReadError::DigestMismatch);
        }
        Ok(digest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::fixtures::Fixtures;
    use std::ptr;

    #[test]
    fn when_opening_an_unaligned_lexicon_then_sections_should_borrow_the_input() {
        let mut storage = vec![0];
        storage.extend(Fixtures::lexicon());
        let bytes = &storage[1..];

        let frame = LexiconFrame::open(bytes, Some(Fixtures::LEXICON_DIGEST)).unwrap();

        assert_eq!(frame.digest, Fixtures::LEXICON_DIGEST);
        assert_eq!(frame.sections().get(1), Some(b"acat".as_slice()));
        assert!(ptr::eq(frame.sections().get(2).unwrap(), &bytes[112..124]));
        assert!(ptr::eq(frame.sections().get(3).unwrap(), &bytes[128..136]));
        assert_eq!(frame.sections().get(0), None);
        assert_eq!(frame.sections().get(4), None);
    }

    #[test]
    fn when_opening_correction_then_empty_sections_should_be_present() {
        let lexicon = Fixtures::lexicon();
        let frame = LexiconFrame::open(&lexicon, None).unwrap();
        let bytes = Fixtures::correction();

        let sections = frame
            .open_correction(&bytes, Some(Fixtures::CORRECTION_DIGEST))
            .unwrap();

        assert_eq!(sections.get(1), Some([].as_slice()));
        assert!(ptr::eq(sections.get(3).unwrap(), &bytes[200..216]));
        assert_eq!(sections.get(9), Some([].as_slice()));
    }

    #[test]
    fn when_opening_completion_then_sections_should_borrow_only_the_index() {
        let bytes = Fixtures::completion();

        let sections = {
            let lexicon = Fixtures::lexicon();
            let frame = LexiconFrame::open(&lexicon, None).unwrap();
            frame
                .open_completion(&bytes, Some(Fixtures::COMPLETION_DIGEST))
                .unwrap()
        };

        assert_eq!(sections.get(1), Some(b"of".as_slice()));
        assert!(ptr::eq(sections.get(4).unwrap(), &bytes[152..160]));
    }

    #[test]
    fn when_only_a_unigram_count_changes_then_both_indexes_should_be_rejected() {
        let mut lexicon = Fixtures::lexicon();
        lexicon[132] = 8;
        let frame = LexiconFrame::open(&lexicon, None).unwrap();

        let correction = frame
            .open_correction(&Fixtures::correction(), None)
            .unwrap_err();
        let completion = frame
            .open_completion(&Fixtures::completion(), None)
            .unwrap_err();

        assert_eq!(correction, ReadError::LexiconMismatch);
        assert_eq!(completion, ReadError::LexiconMismatch);
    }

    #[test]
    fn when_only_an_index_payload_changes_then_its_file_digest_should_detect_it() {
        let lexicon = Fixtures::lexicon();
        let frame = LexiconFrame::open(&lexicon, None).unwrap();
        let mut completion = Fixtures::completion();
        // Change the continuation count while preserving the directory and lexicon binding.
        completion[156..160].copy_from_slice(&6_u32.to_le_bytes());

        let bound = frame.open_completion(&completion, None);
        let verified = frame.open_completion(&completion, Some(Fixtures::COMPLETION_DIGEST));

        assert!(bound.is_ok());
        assert_eq!(verified.unwrap_err(), ReadError::DigestMismatch);
    }

    #[test]
    fn when_the_expected_file_hash_differs_then_open_should_reject_each_kind() {
        let lexicon = Fixtures::lexicon();
        let frame = LexiconFrame::open(&lexicon, None).unwrap();
        let wrong = Some([0; 32]);

        let lexicon_error = LexiconFrame::open(&lexicon, wrong).unwrap_err();
        let correction = frame
            .open_correction(&Fixtures::correction(), wrong)
            .unwrap_err();
        let completion = frame
            .open_completion(&Fixtures::completion(), wrong)
            .unwrap_err();

        assert_eq!(lexicon_error, ReadError::DigestMismatch);
        assert_eq!(correction, ReadError::DigestMismatch);
        assert_eq!(completion, ReadError::DigestMismatch);
    }

    #[test]
    fn when_index_kinds_are_swapped_then_open_should_reject_them() {
        let lexicon = Fixtures::lexicon();
        let frame = LexiconFrame::open(&lexicon, None).unwrap();

        let error = frame
            .open_completion(&Fixtures::correction(), None)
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
        let frame = LexiconFrame::open(&lexicon, None).unwrap();

        for end in 0..lexicon.len() {
            assert!(LexiconFrame::open(&lexicon[..end], None).is_err());
        }
        for end in 0..correction.len() {
            assert!(frame.open_correction(&correction[..end], None).is_err());
        }
        for end in 0..completion.len() {
            assert!(frame.open_completion(&completion[..end], None).is_err());
        }
    }
}
