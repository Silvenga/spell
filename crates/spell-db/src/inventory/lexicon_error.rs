use crate::{ReadError, StringTableError};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LexiconError {
    #[error(transparent)]
    Framing(#[from] ReadError),
    #[error(transparent)]
    Inventory(#[from] StringTableError),
    #[error("lexicon contains {words} words but {counts} unigram counts")]
    CountMismatch { words: usize, counts: usize },
}
