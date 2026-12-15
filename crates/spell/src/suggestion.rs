use crate::Edit;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    text: String,
    word_start: usize,
}

impl Suggestion {
    /// The complete replacement, including the original preceding text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The final word as it appears in the replacement.
    pub fn word(&self) -> &str {
        &self.text[self.word_start..]
    }

    pub(crate) fn new(edit: &Edit, word: &str) -> Self {
        let preceding = edit.preceding_text();
        let mut text = String::with_capacity(preceding.len() + word.len());
        text.push_str(preceding);
        let mut chars = word.chars();
        if edit.original_word().starts_with(char::is_uppercase)
            && let Some(first) = chars.next()
        {
            text.extend(first.to_uppercase());
        }
        text.push_str(chars.as_str());
        Self {
            text,
            word_start: preceding.len(),
        }
    }
}
