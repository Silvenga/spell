#[cfg(feature = "writer")]
mod completion_builder;
mod completion_error;
mod completion_index;
mod continuation_bucket;
mod first_letter_cache;

#[cfg(feature = "writer")]
pub use completion_builder::CompletionBuilder;
pub use completion_error::CompletionError;
pub use completion_index::CompletionIndex;
#[cfg(feature = "writer")]
use completion_index::ContextRecord;
pub use continuation_bucket::ContinuationBucket;
use continuation_bucket::ContinuationRecord;
use first_letter_cache::FirstLetterCache;
pub use first_letter_cache::GlobalCandidates;
