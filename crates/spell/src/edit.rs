/// The original input and the part shared by every replacement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    input: String,
    word_start: usize,
}

impl Edit {
    pub fn input(&self) -> &str {
        &self.input
    }

    pub fn preceding_text(&self) -> &str {
        &self.input[..self.word_start]
    }

    /// Empty when the next word is inserted after trailing whitespace.
    pub fn original_word(&self) -> &str {
        &self.input[self.word_start..]
    }

    pub(crate) fn new(input: &str, word_start: usize) -> Self {
        Self {
            input: input.to_owned(),
            word_start,
        }
    }
}
