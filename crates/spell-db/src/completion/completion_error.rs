use crate::{ReadError, StringTableError};
use std::collections::TryReserveError;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CompletionError {
    #[error(transparent)]
    Framing(#[from] ReadError),
    #[error(transparent)]
    Anchors(#[from] StringTableError),
    #[error("could not allocate anchor usage flags")]
    Allocation(#[from] TryReserveError),
    #[error("context {context} has invalid anchor ID {id}")]
    InvalidAnchor { context: usize, id: u32 },
    #[error("anchor ID {0} is not used by any context")]
    UnusedAnchor(usize),
    #[error("context {0} is not strictly less than the following context")]
    ContextOrder(usize),
    #[error("context {0} has an empty or out-of-bounds continuation bucket")]
    InvalidBucket(usize),
    #[error("continuations precede the first context or have no context")]
    OrphanContinuations,
    #[error("continuation {index} has invalid lexical ID {id}")]
    InvalidTarget { index: usize, id: u32 },
    #[error("continuation {0} is not strictly greater than the preceding target in its bucket")]
    TargetOrder(usize),
    #[error("continuation {0} has a zero count")]
    ZeroCount(usize),
}
