use crate::LookupKey;
use crate::normalizer::{NormalizedString, Normalizer};
use std::ops::Range;
use std::str::CharIndices;

pub enum NormalizedText<'a> {
    Ascii(&'a str),
    Unicode {
        text: NormalizedString,
        source: CharIndices<'a>,
        normalized_offset: usize,
    },
}

impl<'a> NormalizedText<'a> {
    pub fn new(text: &'a str) -> Self {
        if text.is_ascii() {
            return Self::Ascii(text);
        }

        Self::Unicode {
            text: Normalizer::normalize(text),
            source: text.char_indices(),
            normalized_offset: 0,
        }
    }

    // ASCII case does not affect word boundaries, so lowercase only the extracted words.
    pub fn scan_text(&self) -> &str {
        match self {
            Self::Ascii(text) => text,
            Self::Unicode { text, .. } => text.as_str(),
        }
    }

    /// Extract non-overlapping words in scan order, returning their original byte ranges.
    pub fn extract(&mut self, range: Range<usize>) -> (LookupKey, Range<usize>) {
        match self {
            Self::Ascii(text) => (LookupKey::new(&text[range.clone()]), range),
            Self::Unicode {
                text,
                source,
                normalized_offset,
            } => {
                // One scalar can expand into several characters, including a separator
                // after the end of a word. Keep the cursor on original scalar boundaries.
                let mut start = source.offset();
                while *normalized_offset < range.end {
                    let (index, c) = source.next().expect("word range must be within the source");
                    if *normalized_offset <= range.start {
                        start = index;
                    }
                    *normalized_offset += Self::normalized_width(c);
                }
                while source
                    .as_str()
                    .starts_with(|c| Self::normalized_width(c) == 0)
                {
                    source.next();
                }

                let key = LookupKey::from_normalized(text.slice(range));
                (key, start..source.offset())
            }
        }
    }

    fn normalized_width(c: char) -> usize {
        if c.is_ascii() {
            return 1;
        }

        Normalizer::normalize_lowercase(c.to_lowercase())
            .map(char::len_utf8)
            .sum()
    }
}
