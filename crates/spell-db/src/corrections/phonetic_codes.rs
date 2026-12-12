use rphonetic::DoubleMetaphone;
use spell_text::LookupKey;

pub type PhoneticCodesBytes = [u8; 8];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhoneticCodes([[u8; 4]; 2]);

impl PhoneticCodes {
    /// Non-ASCII normalized queries provide no phonetic evidence.
    pub fn for_query(query: &LookupKey) -> Self {
        Self::encode(query.as_str()).unwrap_or(Self([[0; 4]; 2]))
    }

    pub fn shares_sound(self, other: Self) -> bool {
        self.distinct().any(|code| other.contains(&code))
    }

    pub(super) fn encode(word: &str) -> Option<Self> {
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

    pub(super) fn read(record: &PhoneticCodesBytes) -> Self {
        Self([
            record[..4].try_into().unwrap(),
            record[4..].try_into().unwrap(),
        ])
    }

    #[cfg(feature = "writer")]
    pub(super) fn to_bytes(self) -> PhoneticCodesBytes {
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&self.0[0]);
        bytes[4..].copy_from_slice(&self.0[1]);
        bytes
    }

    pub(super) fn contains(self, code: &[u8; 4]) -> bool {
        self.0.contains(code)
    }

    pub(super) fn distinct(self) -> impl Iterator<Item = [u8; 4]> {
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

            assert_eq!(codes, PhoneticCodes([primary, alternate]));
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
