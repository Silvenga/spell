use crate::framing::{ArtifactKind, SectionId};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LayoutError {
    #[error("invalid index language tag")]
    InvalidLanguage,
    #[error("invalid index source metadata")]
    InvalidSources,
    #[error("a lexicon must have a zero-filled digest field")]
    NonzeroLexiconDigest,
    #[error("{kind:?} requires {expected} sections, got {actual}")]
    SectionCount {
        kind: ArtifactKind,
        expected: usize,
        actual: usize,
    },
    #[error("artifact exceeds the v1 size limit")]
    Overflow,
    #[error("file length {0} exceeds the host's addressable buffer size")]
    Unaddressable(u32),
    #[error("directory entry for section {id} does not match its v1 layout")]
    InvalidEntry { id: SectionId },
}
