#[cfg(feature = "writer")]
mod correction_builder;
mod correction_index;
mod edit_index;
#[cfg(feature = "writer")]
mod edit_index_builder;
mod edit_key;
mod misspelling_index;
#[cfg(feature = "writer")]
mod misspelling_index_builder;
mod phonetic_codes;
mod phonetic_index;
#[cfg(feature = "writer")]
mod phonetic_index_builder;

#[cfg(feature = "writer")]
pub use correction_builder::CorrectionBuilder;
pub use correction_index::{CorrectionError, CorrectionIndex};
use edit_index::EditIndex;
pub use edit_index::EditIndexError;
#[cfg(feature = "writer")]
use edit_index_builder::EditIndexBuilder;
use edit_key::EditKey;
pub use edit_key::EditSearch;
use misspelling_index::MisspellingIndex;
pub use misspelling_index::MisspellingIndexError;
#[cfg(feature = "writer")]
use misspelling_index_builder::MisspellingIndexBuilder;
pub use phonetic_codes::PhoneticCodes;
use phonetic_index::PhoneticIndex;
pub use phonetic_index::PhoneticIndexError;
#[cfg(feature = "writer")]
use phonetic_index_builder::PhoneticIndexBuilder;
