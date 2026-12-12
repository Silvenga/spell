use std::str::Utf8Error;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum StringTableError {
    #[error("invalid UTF-8 in string table: {0}")]
    InvalidUtf8(#[from] Utf8Error),
    #[error("string offsets must be complete u32 values from zero through the blob length")]
    InvalidOffsets,
    #[error("invalid byte range for string {0}")]
    InvalidRange(usize),
    #[error("string {0} is not normalized")]
    NotNormalized(usize),
    #[error("string {0} is not strictly greater than the preceding key")]
    InvalidOrder(usize),
}
