use crate::inventory::LexiconSections;
use crate::strings::StringTableBuilder;
use crate::{BuildError, Source};
use spell_text::LookupKey;

pub struct LexiconBuilder;

impl LexiconBuilder {
    pub fn build<'a>(
        entries: impl IntoIterator<Item = (&'a LookupKey, u32)>,
    ) -> Result<Vec<u8>, BuildError> {
        Self::build_with_sources(entries, "und", &[])
    }

    pub fn build_with_sources<'a>(
        entries: impl IntoIterator<Item = (&'a LookupKey, u32)>,
        language: &str,
        sources: &[Source],
    ) -> Result<Vec<u8>, BuildError> {
        let entries = entries.into_iter();
        let minimum = entries.size_hint().0;
        if minimum > StringTableBuilder::MAX_KEYS {
            return Err(BuildError::StringTableOverflow);
        }
        let mut sorted = Vec::new();
        sorted.try_reserve_exact(minimum)?;
        for entry in entries {
            sorted.try_reserve(1)?;
            sorted.push(entry);
        }
        sorted.sort_unstable_by_key(|(key, _)| key.as_str());

        let words = StringTableBuilder::build(sorted.iter().map(|&(key, _)| key))?;
        let mut counts = Vec::new();
        counts.try_reserve_exact(sorted.len())?;
        for (_, count) in sorted {
            counts.push(count.to_le_bytes());
        }
        let sections = LexiconSections {
            words: words.blob(),
            offsets: words.offsets(),
            counts: &counts,
        };
        Ok(sections.write(language, sources)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lexicon;
    use crate::framing::Fixtures;
    use std::iter;

    #[test]
    fn when_entries_are_reordered_then_build_should_preserve_reference_bytes_and_ids() {
        let a = LookupKey::new("a");
        let cat = LookupKey::new("cat");

        let bytes = LexiconBuilder::build([(&cat, 7), (&a, 3)]).unwrap();
        let ordered = LexiconBuilder::build([(&a, 3), (&cat, 7)]).unwrap();

        assert_eq!(bytes, Fixtures::lexicon());
        assert_eq!(ordered, bytes);
        let lexicon = Lexicon::open(bytes, Some(Fixtures::LEXICON_DIGEST)).unwrap();
        let id = lexicon.id(&cat).unwrap();
        assert_eq!(lexicon.word(id), Some("cat"));
        assert_eq!(lexicon.frequency(id), Some(7));
    }

    #[test]
    fn when_keys_share_a_multibyte_prefix_then_round_tripping_should_preserve_count_extremes() {
        let prefix = LookupKey::new("\u{f8}");
        let longer = LookupKey::new("\u{f8}re");

        let bytes = LexiconBuilder::build([(&longer, u32::MAX), (&prefix, 0)]).unwrap();
        let lexicon = Lexicon::open(bytes, None).unwrap();

        let range = lexicon.prefix_range(&prefix);
        let entries = range
            .iter()
            .map(|id| (lexicon.word(id), lexicon.frequency(id)))
            .collect::<Vec<_>>();
        assert_eq!(
            entries,
            [
                (Some("\u{f8}"), Some(0)),
                (Some("\u{f8}re"), Some(u32::MAX))
            ]
        );
    }

    #[test]
    fn when_there_are_no_entries_then_build_should_emit_the_empty_lexicon() {
        let bytes = LexiconBuilder::build([]).unwrap();

        assert_eq!(bytes, Fixtures::empty_lexicon());
        assert!(Lexicon::open(bytes, None).unwrap().is_empty());
    }

    #[test]
    fn when_normalization_leaves_an_empty_key_then_build_should_reject_it() {
        let empty = LookupKey::new("\u{301}");

        let result = LexiconBuilder::build([(&empty, 0)]);

        assert_eq!(result, Err(BuildError::EmptyKey(0)));
    }

    #[test]
    fn when_normalized_keys_collide_then_build_should_reject_equal_and_different_counts() {
        let plain = LookupKey::new("resume");
        let accented = LookupKey::new("R\u{e9}sum\u{e9}");

        for count in [0, 7] {
            let result = LexiconBuilder::build([(&plain, 0), (&accented, count)]);

            assert_eq!(result, Err(BuildError::DuplicateKey(1)));
        }
    }

    #[test]
    fn when_offsets_exceed_v1_then_build_should_fail_before_allocating() {
        let key = LookupKey::new("a");
        let entries = iter::repeat_n((&key, 0), u32::MAX as usize / 4);

        let result = LexiconBuilder::build(entries);

        assert_eq!(result, Err(BuildError::StringTableOverflow));
    }
}
