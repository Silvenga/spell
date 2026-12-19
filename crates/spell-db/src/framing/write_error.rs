use crate::framing::{LayoutError, SectionId};
use std::collections::TryReserveError;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum WriteError {
    #[error("packed index exceeds 64 MiB")]
    TooLarge,
    #[error("could not compress the index within 64 MiB")]
    Compression,
    #[error(transparent)]
    Layout(#[from] LayoutError),
    #[error("section {id} has {length} bytes, expected a multiple of {width}")]
    PartialElement {
        id: SectionId,
        length: usize,
        width: u32,
    },
    #[error("could not allocate the artifact buffer")]
    Allocation(#[from] TryReserveError),
}
