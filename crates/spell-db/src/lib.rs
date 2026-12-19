#[cfg(feature = "writer")]
mod build_error;
mod completion;
mod corrections;
mod framing;
mod inventory;
mod source;
mod strings;

#[cfg(feature = "writer")]
pub use build_error::BuildError;
#[cfg(feature = "writer")]
pub use completion::CompletionBuilder;
pub use completion::{CompletionError, CompletionIndex, ContinuationBucket, GlobalCandidates};
#[cfg(feature = "writer")]
pub use corrections::CorrectionBuilder;
pub use corrections::{
    CorrectionError, CorrectionIndex, EditIndexError, EditModel, EditSearch, MisspellingIndexError,
    PhoneticCodes, PhoneticIndexError,
};
#[cfg(feature = "writer")]
pub use framing::WriteError;
pub use framing::{LayoutError, ReadError};
#[cfg(feature = "writer")]
pub use inventory::LexiconBuilder;
pub use inventory::{LexicalId, LexicalRange, Lexicon, LexiconError};
pub use source::Source;
pub use strings::StringTableError;

pub type Sha256Digest = [u8; 32];
pub const FORMAT_VERSION: u32 = framing::Header::VERSION;
