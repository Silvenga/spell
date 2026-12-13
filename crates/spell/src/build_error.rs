use std::error::Error;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BuildError {
    #[error("invalid lexicon")]
    InvalidLexicon {
        source: Box<dyn Error + Send + Sync>,
    },
    #[error("invalid correction index")]
    InvalidCorrectionIndex {
        source: Box<dyn Error + Send + Sync>,
    },
    #[error("invalid completion index")]
    InvalidCompletionIndex {
        source: Box<dyn Error + Send + Sync>,
    },
}
