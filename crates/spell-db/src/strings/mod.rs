mod string_table;
#[cfg(feature = "writer")]
mod string_table_builder;
mod string_table_error;

pub use string_table::{StringOffset, StringTable};
#[cfg(feature = "writer")]
pub use string_table_builder::StringTableBuilder;
pub use string_table_error::StringTableError;
