use crate::framing::{ArtifactKind, LayoutError, SectionId};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ReadError {
    #[error("compressed or decoded index exceeds 64 MiB")]
    TooLarge,
    #[error("expected one complete Zstandard frame; regenerate the indexes with spell-gen")]
    InvalidFrame,
    #[error("legacy v1 layout without metadata; regenerate the indexes with spell-gen")]
    LegacyLayout,
    #[error("index language differs from the lexicon")]
    LanguageMismatch,
    #[error("truncated artifact")]
    Truncated,
    #[error("invalid SPELLIDX magic")]
    InvalidMagic,
    #[error("unsupported artifact version {0}")]
    UnsupportedVersion(u32),
    #[error("expected {expected:?}, got artifact kind {actual}")]
    UnexpectedKind { expected: ArtifactKind, actual: u32 },
    #[error("expected {expected} bytes, got {actual}")]
    LengthMismatch { expected: u32, actual: usize },
    #[error(transparent)]
    Layout(#[from] LayoutError),
    #[error("nonzero padding before section {0}")]
    InvalidPadding(SectionId),
    #[error("artifact SHA-256 differs from the expected digest")]
    DigestMismatch,
    #[error("index was built for a different lexicon")]
    LexiconMismatch,
}
