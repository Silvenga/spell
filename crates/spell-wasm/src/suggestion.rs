use serde::Serialize;
use tsify::Tsify;

#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion<'a> {
    text: &'a str,
    word: &'a str,
    /// Start of the word in text, in UTF-16 code units.
    selection_start: usize,
    /// Exclusive end of the word in text, in UTF-16 code units.
    selection_end: usize,
}

impl<'a> Suggestion<'a> {
    pub fn new(suggestion: &'a spell::Suggestion, selection_start: usize) -> Self {
        let word = suggestion.word();
        Self {
            text: suggestion.text(),
            word,
            selection_start,
            selection_end: selection_start + word.encode_utf16().count(),
        }
    }
}
