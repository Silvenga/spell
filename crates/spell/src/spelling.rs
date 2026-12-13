/// Lexicon membership of the active word, independent of the suggestions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spelling {
    Known,
    Unknown,
    /// There is no active word. Next-word suggestions may still be available.
    NoWord,
}
