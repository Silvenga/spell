#[cfg(feature = "writer")]
mod build_error;
mod completion;
mod corrections;
mod framing;
mod lexicon;
#[cfg(feature = "writer")]
mod lexicon_builder;
mod string_table;
#[cfg(feature = "writer")]
mod string_table_builder;

#[cfg(feature = "writer")]
pub use build_error::BuildError;
#[cfg(feature = "writer")]
pub use completion::CompletionBuilder;
pub use completion::{CompletionError, CompletionIndex, ContinuationBucket, GlobalCandidates};
#[cfg(feature = "writer")]
pub use corrections::CorrectionBuilder;
pub use corrections::{
    CorrectionError, CorrectionIndex, EditIndexError, EditSearch, MisspellingIndexError,
    PhoneticCodes, PhoneticIndexError,
};
#[cfg(feature = "writer")]
pub use framing::WriteError;
pub use framing::{LayoutError, ReadError};
pub use lexicon::{LexicalId, LexicalRange, Lexicon, LexiconError};
#[cfg(feature = "writer")]
pub use lexicon_builder::LexiconBuilder;
pub use string_table::StringTableError;

pub type Sha256Digest = [u8; 32];
