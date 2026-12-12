use rphonetic::DoubleMetaphone;
use spell_text::LookupKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhoneticCodes([[u8; 4]; 2]);

impl PhoneticCodes {
    /// Non-ASCII normalized queries provide no phonetic evidence.
    pub fn for_query(query: &LookupKey) -> Self {
        Self::encode(query.as_str()).unwrap_or(Self([[0; 4]; 2]))
    }

    pub fn shares_sound(self, other: Self) -> bool {
        self.distinct().any(|code| other.0.contains(&code))
    }

    pub(crate) fn encode(word: &str) -> Option<Self> {
        // rphonetic 4.0.3 slices at byte offsets that can split a multibyte character.
        if !word.is_ascii() {
            return None;
        }
        let result = DoubleMetaphone::new(Some(4)).double_metaphone(word);
        let pair = [result.primary(), result.alternate()].map(|code| {
            let mut bytes = [0; 4];
            bytes[..code.len()].copy_from_slice(code.as_bytes());
            bytes
        });
        Some(Self(pair))
    }

    pub(crate) fn from_record(record: &[u8; 8]) -> Self {
        Self([
            record[..4].try_into().unwrap(),
            record[4..].try_into().unwrap(),
        ])
    }

    pub(crate) fn pair(self) -> [[u8; 4]; 2] {
        self.0
    }

    pub(crate) fn distinct(self) -> impl Iterator<Item = [u8; 4]> {
        let count = if self.0[0] == self.0[1] { 1 } else { 2 };
        self.0
            .into_iter()
            .take(count)
            .filter(|code| *code != [0; 4])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_encoding_reference_words_then_codes_should_preserve_order_spaces_and_padding() {
        for (word, primary, alternate) in [
            ("Smith", *b"SM0\0", *b"XMT\0"),
            ("raj", *b"RJ\0\0", *b"R \0\0"),
            ("synchronized", *b"SNXR", *b"SNKR"),
            ("h", [0; 4], [0; 4]),
        ] {
            let codes = PhoneticCodes::for_query(&LookupKey::new(word));

            assert_eq!(codes.pair(), [primary, alternate]);
        }
    }

    #[test]
    fn when_a_query_remains_non_ascii_then_it_should_have_no_sound_evidence() {
        let query = LookupKey::new("c\u{f8}t");

        let codes = PhoneticCodes::for_query(&query);

        assert_eq!(codes.distinct().count(), 0);
        assert!(!codes.shares_sound(codes));
    }
}
