use spell_text::LookupKey;

#[derive(Debug, PartialEq, Eq)]
pub enum Anchor {
    None,
    One(LookupKey),
    Two(LookupKey, LookupKey),
}

impl Anchor {
    pub(super) fn advance(self, word: LookupKey) -> Self {
        match self {
            Self::None => Self::One(word),
            Self::One(previous) | Self::Two(_, previous) => Self::Two(previous, word),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_the_anchor_is_empty_then_advance_should_store_the_first_word() {
        let anchor = Anchor::None;

        let advanced = anchor.advance(LookupKey::new("time"));

        assert_eq!(advanced, Anchor::One(LookupKey::new("time")));
    }

    #[test]
    fn when_the_anchor_has_one_word_then_advance_should_append_the_second_word() {
        let anchor = Anchor::One(LookupKey::new("time"));

        let advanced = anchor.advance(LookupKey::new("of"));

        assert_eq!(
            advanced,
            Anchor::Two(LookupKey::new("time"), LookupKey::new("of"))
        );
    }

    #[test]
    fn when_the_anchor_has_two_words_then_advance_should_drop_the_oldest_word() {
        let anchor = Anchor::Two(LookupKey::new("time"), LookupKey::new("of"));

        let advanced = anchor.advance(LookupKey::new("flight"));

        assert_eq!(
            advanced,
            Anchor::Two(LookupKey::new("of"), LookupKey::new("flight"))
        );
    }
}
