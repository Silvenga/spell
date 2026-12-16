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
    #[serde(skip_serializing_if = "Option::is_none")]
    metadata: Option<&'a [(&'static str, String)]>,
}

impl<'a> Suggestion<'a> {
    pub fn new(
        text: &'a str,
        word: &'a str,
        selection_start: usize,
        metadata: Option<&'a [(&'static str, String)]>,
    ) -> Self {
        Self {
            text,
            word,
            selection_start,
            selection_end: selection_start + word.encode_utf16().count(),
            metadata,
        }
    }
}
