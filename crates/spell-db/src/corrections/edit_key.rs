#[cfg(feature = "writer")]
use crate::BuildError;
use spell_text::LookupKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EditKey(u64);

impl EditKey {
    const PREFIX_LEN: usize = 7;
    const SYMBOL_BITS: usize = 5;
    const APOSTROPHE: u64 = 27;

    pub fn from_encoded(value: u64) -> Option<Self> {
        if value >> (Self::PREFIX_LEN * Self::SYMBOL_BITS) != 0 {
            return None;
        }
        let mut remaining = value;
        while remaining != 0 {
            let symbol = remaining & 0b11111;
            if !(1..=Self::APOSTROPHE).contains(&symbol) {
                return None;
            }
            remaining >>= Self::SYMBOL_BITS;
        }
        Some(Self(value))
    }

    pub fn encoded(self) -> u64 {
        self.0
    }

    #[cfg(feature = "writer")]
    pub fn inventory(word: &str) -> Result<Vec<(Self, u32)>, BuildError> {
        let prefix: Vec<_> = word.chars().take(Self::PREFIX_LEN).collect();
        let mut keys = Self::deletions(&prefix, 3)
            .collect::<Result<Vec<_>, _>>()
            .map_err(BuildError::InvalidEditSymbol)?;
        keys.sort_unstable();
        keys.dedup();
        Ok(keys)
    }

    pub fn probes(query: &LookupKey, search: EditSearch) -> Vec<Self> {
        let prefix: Vec<_> = query.as_str().chars().take(Self::PREFIX_LEN).collect();
        let radius = match search {
            EditSearch::Correction => 2,
            EditSearch::WidenedCorrection => 3,
            EditSearch::FuzzyPrefix if prefix.len() >= 4 => 1,
            EditSearch::WidenedFuzzyPrefix if prefix.len() == Self::PREFIX_LEN => 3,
            EditSearch::FuzzyPrefix | EditSearch::WidenedFuzzyPrefix => return Vec::new(),
        };

        let mut keys = Vec::new();
        for (key, depth) in Self::deletions(&prefix, radius).flatten() {
            keys.push(key);
            // A seven-character inventory prefix always retains at least four symbols.
            if search == EditSearch::FuzzyPrefix && prefix.len() == 4 && depth == 1 {
                let stem = key.0 << Self::SYMBOL_BITS;
                keys.extend((1..=Self::APOSTROPHE).map(|symbol| Self(stem | symbol)));
            }
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    fn deletions(prefix: &[char], radius: u32) -> impl Iterator<Item = Result<(Self, u32), char>> {
        (0..1_u32 << prefix.len())
            .filter(move |mask| mask.count_ones() <= radius)
            .map(move |mask| {
                let mut value = 0;
                for (index, &character) in prefix.iter().enumerate() {
                    if mask & (1 << index) != 0 {
                        continue;
                    }
                    let symbol = match character {
                        'a'..='z' => u64::from(character) - u64::from('a') + 1,
                        '\'' => Self::APOSTROPHE,
                        other => return Err(other),
                    };
                    value = (value << Self::SYMBOL_BITS) | symbol;
                }
                Ok((Self(value), mask.count_ones()))
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditSearch {
    /// Probe through radius two and read the first slice of each bucket.
    Correction,
    /// Probe through radius three and read full buckets.
    WidenedCorrection,
    /// From four characters, probe through radius one and read full buckets.
    FuzzyPrefix,
    /// From seven characters, probe through radius three and read full buckets.
    WidenedFuzzyPrefix,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_reading_encoded_keys_then_only_valid_symbol_groups_should_be_accepted() {
        for value in [0, 1, 26, 27, 29_926_223_739] {
            assert_eq!(EditKey::from_encoded(value).unwrap().encoded(), value);
        }
        for value in [28, 31, 32, 1025, (1 << 35) | 29_926_223_739] {
            assert_eq!(EditKey::from_encoded(value), None);
        }
    }

    #[cfg(feature = "writer")]
    #[test]
    fn when_letters_repeat_then_inventory_keys_should_keep_each_depth_once() {
        let keys = EditKey::inventory("aaa").unwrap();

        assert_eq!(
            keys,
            [
                (EditKey(0), 3),
                (EditKey(1), 2),
                (EditKey(33), 1),
                (EditKey(1057), 0),
            ]
        );
    }

    #[cfg(feature = "writer")]
    #[test]
    fn when_an_inventory_symbol_is_invalid_then_only_the_first_seven_characters_should_matter() {
        let invalid = EditKey::inventory("abcdef\u{f8}");
        let valid = EditKey::inventory("abcdefg\u{f8}").unwrap();

        assert_eq!(invalid, Err(BuildError::InvalidEditSymbol('\u{f8}')));
        assert_eq!(valid.len(), 64);
        assert_eq!(valid.last(), Some(&(EditKey(1_144_132_807), 0)));
    }

    #[test]
    fn when_a_query_symbol_is_invalid_then_probes_deleting_it_should_survive() {
        let query = LookupKey::new("A\u{f8}\u{2019}");

        let ordinary = EditKey::probes(&query, EditSearch::Correction);
        let widened = EditKey::probes(&query, EditSearch::WidenedCorrection);

        assert_eq!(ordinary, [EditKey(1), EditKey(27), EditKey(59)]);
        assert_eq!(widened, [EditKey(0), EditKey(1), EditKey(27), EditKey(59)]);
    }

    #[test]
    fn when_a_fuzzy_query_has_four_letters_then_probes_should_extend_each_three_letter_stem() {
        let query = LookupKey::new("flix");

        let probes = EditKey::probes(&query, EditSearch::FuzzyPrefix);

        assert_eq!(probes.len(), 4 + 4 * 27);
        assert!(probes.contains(&EditKey(6537))); // fli
        assert!(probes.contains(&EditKey(209_191))); // flig
        assert!(probes.contains(&EditKey(209_211))); // fli'
    }

    #[test]
    fn when_a_fuzzy_query_widens_then_it_should_require_seven_characters() {
        let short = LookupKey::new("abc");
        let six = LookupKey::new("abcdef");
        let long = LookupKey::new("abcdefgh");

        assert!(EditKey::probes(&short, EditSearch::FuzzyPrefix).is_empty());
        assert!(EditKey::probes(&six, EditSearch::WidenedFuzzyPrefix).is_empty());
        assert_eq!(EditKey::probes(&long, EditSearch::FuzzyPrefix).len(), 8);
        assert_eq!(
            EditKey::probes(&long, EditSearch::WidenedFuzzyPrefix).len(),
            64
        );
    }
}
