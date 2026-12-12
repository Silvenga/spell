use crate::corrections::TargetStart;
use crate::inventory::LexicalIdBytes;
use crate::strings::StringTableBuilder;
use crate::{BuildError, Lexicon};
use spell_text::LookupKey;

pub struct MisspellingIndexBuilder {
    queries: StringTableBuilder,
    starts: Vec<TargetStart>,
    targets: Vec<LexicalIdBytes>,
}

impl MisspellingIndexBuilder {
    const MAX_TARGETS: usize = u32::MAX as usize / size_of::<LexicalIdBytes>();

    pub fn build<'a>(
        lexicon: &Lexicon,
        pairs: impl IntoIterator<Item = (&'a LookupKey, &'a LookupKey)>,
    ) -> Result<Self, BuildError> {
        let mut sorted = Vec::new();
        for (query, target) in pairs {
            let id = lexicon
                .id(target)
                .ok_or_else(|| BuildError::UnknownMisspellingTarget(target.as_str().to_owned()))?;
            sorted.try_reserve(1)?;
            sorted.push((query, id));
        }
        sorted.sort_unstable();
        sorted.dedup();
        if sorted.len() > Self::MAX_TARGETS {
            return Err(BuildError::MisspellingTargetOverflow);
        }

        let mut queries = Vec::new();
        let mut starts = vec![0_u32.to_le_bytes()];
        let mut targets = Vec::new();
        targets.try_reserve_exact(sorted.len())?;
        for group in sorted.chunk_by(|left, right| left.0 == right.0) {
            if queries.len() == StringTableBuilder::MAX_KEYS {
                return Err(BuildError::StringTableOverflow);
            }
            queries.try_reserve(1)?;
            queries.push(group[0].0);
            targets.extend(group.iter().map(|&(_, id)| id.to_le_bytes()));
            starts.try_reserve(1)?;
            starts.push((targets.len() as u32).to_le_bytes());
        }
        Ok(Self {
            queries: StringTableBuilder::build(queries.into_iter())?,
            starts,
            targets,
        })
    }

    pub fn queries(&self) -> &StringTableBuilder {
        &self.queries
    }

    pub fn starts(&self) -> &[TargetStart] {
        &self.starts
    }

    pub fn targets(&self) -> &[LexicalIdBytes] {
        &self.targets
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LexiconBuilder;
    use crate::corrections::misspelling_index::MisspellingIndex;

    #[test]
    fn when_normalized_pairs_overlap_then_lookup_should_keep_all_distinct_targets_in_id_order() {
        let [field, file, resume] = ["field", "file", "resume"].map(LookupKey::new);
        let bytes = LexiconBuilder::build([(&resume, 1), (&file, 0), (&field, 2)]).unwrap();
        let lexicon = Lexicon::open(&bytes, None).unwrap();
        let pairs = [
            ("RESUM", "R\u{e9}sum\u{e9}"),
            ("fiel", "file"),
            ("r\u{e9}sum", "resume"),
            ("Fiel", "field"),
        ]
        .map(|(query, target)| (LookupKey::new(query), LookupKey::new(target)));

        let entries = pairs.iter().map(|(query, target)| (query, target));
        let built = MisspellingIndexBuilder::build(&lexicon, entries).unwrap();
        let index = MisspellingIndex::read(
            built.queries().blob(),
            built.queries().offsets(),
            built.starts(),
            built.targets(),
            lexicon.len(),
        )
        .unwrap();

        let [fiel, resum] = ["FIEL", "resum"].map(LookupKey::new);
        let expected = [&field, &file].map(|word| lexicon.id(word).unwrap());
        assert!(index.targets(&fiel).eq(expected));
        assert!(index.targets(&resum).eq(lexicon.id(&resume)));
        assert_eq!(index.targets(&LookupKey::new("fie")).len(), 0);
    }

    #[test]
    fn when_the_target_is_unknown_then_build_should_identify_it() {
        let bytes = LexiconBuilder::build([]).unwrap();
        let lexicon = Lexicon::open(&bytes, None).unwrap();
        let query = LookupKey::new("fiel");
        let target = LookupKey::new("file");

        let result = MisspellingIndexBuilder::build(&lexicon, [(&query, &target)]);

        assert_eq!(
            result.err(),
            Some(BuildError::UnknownMisspellingTarget("file".to_owned()))
        );
    }
}
