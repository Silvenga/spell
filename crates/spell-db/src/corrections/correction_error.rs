use crate::ReadError;
use crate::corrections::{EditIndexError, MisspellingIndexError, PhoneticIndexError};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CorrectionError {
    #[error("invalid or unsupported correction edit model")]
    InvalidEditModel,
    #[error(transparent)]
    Framing(#[from] ReadError),
    #[error(transparent)]
    Edits(#[from] EditIndexError),
    #[error(transparent)]
    Phonetics(#[from] PhoneticIndexError),
    #[error(transparent)]
    Misspellings(#[from] MisspellingIndexError),
}
