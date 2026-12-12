use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// Normalized text for inventory entries, corpus counts, spelling pairs, and queries.
/// A key can also represent a partial word or an empty prefix.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LookupKey(String);

impl LookupKey {
    /// Lowercases, maps U+2019 to an ASCII apostrophe, then removes nonspacing marks after NFD.
    pub fn new(text: &str) -> Self {
        if text.is_ascii() {
            return Self(text.to_ascii_lowercase());
        }

        let normalized = text
            .to_lowercase()
            .chars()
            .map(|c| if c == '’' { '\'' } else { c })
            .nfd()
            .filter(|c| c.general_category() != GeneralCategory::NonspacingMark)
            .collect();

        Self(normalized)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::LookupKey;

    #[test]
    fn when_accents_or_case_differ_then_lookup_keys_should_match() {
        let spellings = [
            "Résumé",
            "résumé",
            "Re\u{301}sume\u{301}",
            "resume",
            "ReSuMe",
        ];

        let keys = spellings.map(LookupKey::new);

        assert_eq!(keys.each_ref().map(LookupKey::as_str), ["resume"; 5]);
    }

    #[test]
    fn when_apostrophes_differ_then_lookup_keys_should_use_ascii() {
        let spellings = ["DON’T", "Don't"];

        let [curly, straight] = spellings.map(LookupKey::new);

        assert_eq!(curly, straight);
        assert_eq!(curly.as_str(), "don't");
    }

    #[test]
    fn when_regional_spellings_differ_then_lookup_keys_should_stay_distinct() {
        let spellings = ["Color", "Colour", "Synchronized", "Synchronised"];

        let keys = spellings.map(LookupKey::new);

        assert_eq!(
            keys.each_ref().map(LookupKey::as_str),
            ["color", "colour", "synchronized", "synchronised"]
        );
    }

    #[test]
    fn when_mark_categories_differ_then_only_nonspacing_marks_should_be_removed() {
        let text = "a\u{093e}\u{20dd}\u{0301}\u{fe0f}";

        let key = LookupKey::new(text);

        assert_eq!(key.as_str(), "a\u{093e}\u{20dd}");
    }

    #[test]
    fn when_lowercasing_unicode_then_keys_should_preserve_context_and_compatibility_forms() {
        let text = "  ΟΣ, Straße, ﬂight!  ";

        let key = LookupKey::new(text);

        assert_eq!(key.as_str(), "  ος, straße, ﬂight!  ");
    }

    #[test]
    fn when_input_is_empty_then_the_key_should_be_empty() {
        assert_eq!(LookupKey::new("").as_str(), "");
    }

    #[test]
    fn when_normalized_again_then_lookup_keys_should_stay_the_same() {
        let key = LookupKey::new("Résumé’s Café");

        let repeated = LookupKey::new(key.as_str());

        assert_eq!(repeated, key);
    }
}
