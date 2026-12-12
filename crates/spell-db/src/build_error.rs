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
    #[error("could not allocate a builder buffer")]
    Allocation(#[from] TryReserveError),
    #[error(transparent)]
    Framing(#[from] WriteError),
}
