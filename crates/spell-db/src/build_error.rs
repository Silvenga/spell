use crate::framing::WriteError;
use std::collections::TryReserveError;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BuildError {
    #[error("empty key at sorted index {0}")]
    EmptyKey(usize),
    #[error("duplicate key at sorted index {0}")]
    DuplicateKey(usize),
    #[error("key at string table index {0} precedes the previous key")]
    UnsortedKey(usize),
    #[error("string table exceeds the v1 size limit")]
    StringTableOverflow,
    #[error("completion target {0:?} is missing from the lexicon")]
    UnknownTarget(String),
    #[error("zero continuation count at sorted index {0}")]
    ZeroContinuationCount(usize),
    #[error("duplicate context and target at sorted index {0}")]
    DuplicateContinuation(usize),
    #[error("completion records exceed the v1 size limit")]
    CompletionOverflow,
    #[error("cannot encode {0:?} in an inventory edit prefix")]
    InvalidEditSymbol(char),
    #[error("edit index exceeds the v1 size limit")]
    EditIndexOverflow,
    #[error("non-ASCII inventory word at lexical ID {0} cannot be encoded phonetically")]
    NonAsciiWord(usize),
    #[error("phonetic index exceeds the v1 size limit")]
    PhoneticIndexOverflow,
    #[error("misspelling target {0:?} is absent from the lexicon")]
    UnknownMisspellingTarget(String),
    #[error("misspelling targets exceed the v1 size limit")]
    MisspellingTargetOverflow,
    #[error("could not allocate a builder buffer")]
    Allocation(#[from] TryReserveError),
    #[error(transparent)]
    Framing(#[from] WriteError),
}
