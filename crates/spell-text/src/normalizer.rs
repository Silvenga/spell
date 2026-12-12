use std::ops::Range;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

pub struct Normalizer;

impl Normalizer {
    pub fn normalize(text: &str) -> NormalizedString {
        if text.is_ascii() {
            return NormalizedString(text.to_ascii_lowercase());
        }

        NormalizedString(Self::normalize_lowercase(text.to_lowercase().chars()).collect())
    }

    pub fn normalize_lowercase(
        lowercase: impl Iterator<Item = char>,
    ) -> impl Iterator<Item = char> {
        lowercase
            .map(|c| if c == '’' { '\'' } else { c })
            .nfd()
            .filter(|c| c.general_category() != GeneralCategory::NonspacingMark)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NormalizedString(String);

impl NormalizedString {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn slice(&self, range: Range<usize>) -> Self {
        Self(self.0[range].to_owned())
    }
}
