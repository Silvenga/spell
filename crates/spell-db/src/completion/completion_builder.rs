use crate::completion::{
    AnchorId, CompletionSections, ContextRecord, ContextRecordBytes, ContinuationRecord,
    ContinuationRecordBytes,
};
use crate::strings::StringTableBuilder;
use crate::{BuildError, LexicalId, Lexicon, Source};
use spell_text::LookupKey;
use std::collections::BTreeMap;

pub struct CompletionBuilder {
    contexts: Vec<ContextRecordBytes>,
    continuations: Vec<ContinuationRecordBytes>,
}

impl CompletionBuilder {
    const MAX_CONTINUATIONS: usize = u32::MAX as usize / size_of::<ContinuationRecordBytes>();
    const MAX_CONTEXTS: usize = u32::MAX as usize / size_of::<ContextRecordBytes>();

    /// Each input supplies unordered, final counts with the target as the last word.
    pub fn build<'a>(
        lexicon: &Lexicon,
        bigrams: impl IntoIterator<Item = ([&'a LookupKey; 2], u32)>,
        trigrams: impl IntoIterator<Item = ([&'a LookupKey; 3], u32)>,
    ) -> Result<Vec<u8>, BuildError> {
        Self::build_with_sources(lexicon, bigrams, trigrams, &[])
    }

    pub fn build_with_sources<'a>(
        lexicon: &Lexicon,
        bigrams: impl IntoIterator<Item = ([&'a LookupKey; 2], u32)>,
        trigrams: impl IntoIterator<Item = ([&'a LookupKey; 3], u32)>,
        sources: &[Source],
    ) -> Result<Vec<u8>, BuildError> {
        let bigrams = bigrams
            .into_iter()
            .map(|([latest, target], count)| (None, latest, target, count));
        let trigrams = trigrams
            .into_iter()
            .map(|([older, latest, target], count)| (Some(older), latest, target, count));
        let entries = bigrams.chain(trigrams);
        let minimum = entries.size_hint().0;
        if minimum > Self::MAX_CONTINUATIONS {
            return Err(BuildError::CompletionOverflow);
        }

        let mut rows = Vec::new();
        rows.try_reserve_exact(minimum)?;
        let mut anchors = BTreeMap::new();
        for (older, latest, target, count) in entries {
            if rows.len() == Self::MAX_CONTINUATIONS {
                return Err(BuildError::CompletionOverflow);
            }
            let target = lexicon
                .id(target)
                .ok_or_else(|| BuildError::UnknownTarget(target.as_str().to_owned()))?;
            if let Some(key) = older {
                anchors.insert(key, 0);
            }
            anchors.insert(latest, 0);
            rows.try_reserve(1)?;
            rows.push(Row {
                context: (older, latest),
                target,
                count,
            });
        }

        let table = StringTableBuilder::build(anchors.keys().copied())?;
        for (position, slot) in anchors.values_mut().enumerate() {
            *slot = AnchorId::from_index(position).value();
        }
        rows.sort_unstable_by_key(|row| (row.context, row.target));
        let mut builder = Self {
            contexts: Vec::new(),
            continuations: Vec::new(),
        };
        builder.continuations.try_reserve_exact(rows.len())?;
        for bucket in rows.chunk_by(|a, b| a.context == b.context) {
            let (older, latest) = bucket[0].context;
            let older = older.map_or(0, |key| anchors[key]);
            builder.add_bucket(older, anchors[latest], bucket)?;
        }
        drop(rows);
        drop(anchors);

        let sections = CompletionSections {
            anchors: table.blob(),
            offsets: table.offsets(),
            contexts: &builder.contexts,
            continuations: &builder.continuations,
        };
        Ok(sections.write(lexicon.frame(), sources)?)
    }

    fn add_bucket(&mut self, older: u32, latest: u32, rows: &[Row]) -> Result<(), BuildError> {
        if self.contexts.len() == Self::MAX_CONTEXTS {
            return Err(BuildError::CompletionOverflow);
        }
        let start =
            u32::try_from(self.continuations.len()).map_err(|_| BuildError::CompletionOverflow)?;
        let context = ContextRecord {
            older,
            latest,
            start,
        };
        self.contexts.try_reserve(1)?;
        self.contexts.push(context.to_le_bytes());

        let mut previous = None;
        for row in rows {
            if previous == Some(row.target) {
                return Err(BuildError::DuplicateContinuation(self.continuations.len()));
            }
            if row.count == 0 {
                return Err(BuildError::ZeroContinuationCount(self.continuations.len()));
            }
            let continuation = ContinuationRecord {
                target: row.target.to_le_bytes(),
                count: row.count,
            };
            self.continuations.push(continuation.to_le_bytes());
            previous = Some(row.target);
        }
        Ok(())
    }
}

struct Row<'a> {
    context: (Option<&'a LookupKey>, &'a LookupKey),
    target: LexicalId,
    count: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::Fixtures;
    use crate::{CompletionIndex, LexiconBuilder};
    use std::iter;

    #[test]
    fn when_building_the_reference_index_then_bytes_should_match_exactly() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let of_cat = ["of", "cat"].map(LookupKey::new);

        let bytes = CompletionBuilder::build(&lexicon, [(of_cat.each_ref(), 5)], []).unwrap();

        assert_eq!(bytes, Fixtures::completion());
    }

    #[test]
    fn when_there_are_no_counts_then_build_should_emit_the_empty_index() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(inventory, None).unwrap();

        let bytes = CompletionBuilder::build(&lexicon, [], []).unwrap();

        assert_eq!(bytes, Fixtures::empty_completion());
        assert!(CompletionIndex::open(&lexicon, bytes, None).is_ok());
    }

    #[test]
    fn when_targets_are_unordered_then_build_should_preserve_direct_counts() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let [time, of, cat, a] = ["time", "of", "cat", "a"].map(LookupKey::new);

        let bytes = CompletionBuilder::build(
            &lexicon,
            [([&of, &cat], 5), ([&of, &a], 3)],
            [([&time, &of, &cat], 2)],
        )
        .unwrap();

        assert_eq!(bytes, Fixtures::two_contexts());
    }

    #[test]
    fn when_contexts_are_reordered_then_rebuilds_should_preserve_bytes_and_lookups() {
        let [cat, runs, fast] = ["cat", "runs", "fast"].map(LookupKey::new);
        let inventory = LexiconBuilder::build([(&cat, 5), (&runs, 0), (&fast, 3)]).unwrap();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let a = LookupKey::new("a");
        let bigrams = [([&a, &cat], 1), ([&cat, &runs], 2), ([&runs, &fast], 1)];
        let trigrams = [([&a, &cat, &runs], 1), ([&cat, &runs, &fast], 1)];

        let bytes = CompletionBuilder::build(&lexicon, bigrams, trigrams).unwrap();
        let reversed = CompletionBuilder::build(
            &lexicon,
            bigrams.into_iter().rev(),
            trigrams.into_iter().rev(),
        )
        .unwrap();
        assert_eq!(bytes, reversed);
        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();

        let target = lexicon.id(&runs).unwrap();
        let one = index.bucket(None, &cat).unwrap();
        let two = index.bucket(Some(&a), &cat).unwrap();

        assert_eq!(one.count(target), Some(2));
        assert!(two.matches(&lexicon.prefix_range(&runs)).eq([(target, 1)]));
    }

    #[test]
    fn when_a_bucket_skips_a_lexical_id_then_prefix_matches_should_preserve_full_width_counts() {
        let words = ["fan", "fig", "fit"].map(LookupKey::new);
        let inventory = LexiconBuilder::build(words.iter().map(|word| (word, 0))).unwrap();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let anchor = LookupKey::new("\u{f8}");
        let [fan, _, fit] = words.each_ref();
        let target = lexicon.id(fit).unwrap();
        let range = lexicon.prefix_range(&LookupKey::new("fi"));

        let bytes = CompletionBuilder::build(
            &lexicon,
            [([&anchor, fan], 1), ([&anchor, fit], 0x1234_5678)],
            [],
        )
        .unwrap();
        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();
        let bucket = index.bucket(None, &anchor).unwrap();

        assert!(bucket.matches(&range).eq([(target, 0x1234_5678)]));
        assert_eq!(bucket.count(target), Some(0x1234_5678));
    }

    #[test]
    fn when_normalized_tuples_repeat_then_build_should_reject_duplicate_counts() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let first = ["Time", "of", "cat"].map(LookupKey::new);
        let second = ["time", "OF", "cat"].map(LookupKey::new);

        for count in [1, 2] {
            let result = CompletionBuilder::build(
                &lexicon,
                [],
                [(first.each_ref(), 1), (second.each_ref(), count)],
            );

            assert_eq!(result, Err(BuildError::DuplicateContinuation(1)));
        }
    }

    #[test]
    fn when_a_count_row_is_invalid_then_build_should_report_the_cause() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let empty = ["", "cat"].map(LookupKey::new);
        let missing = ["of", "dog"].map(LookupKey::new);
        let valid = ["of", "cat"].map(LookupKey::new);

        let anchor = CompletionBuilder::build(&lexicon, [(empty.each_ref(), 1)], []);
        let target = CompletionBuilder::build(&lexicon, [(missing.each_ref(), 1)], []);
        let count = CompletionBuilder::build(&lexicon, [(valid.each_ref(), 0)], []);

        assert_eq!(anchor, Err(BuildError::EmptyKey(0)));
        assert_eq!(target, Err(BuildError::UnknownTarget("dog".to_owned())));
        assert_eq!(count, Err(BuildError::ZeroContinuationCount(0)));
    }

    #[test]
    fn when_combined_counts_exceed_v1_then_build_should_fail_before_allocating() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let bigram = ["of", "cat"].map(LookupKey::new);
        let trigram = ["time", "of", "cat"].map(LookupKey::new);
        let bigrams = iter::repeat_n((bigram.each_ref(), 1), u32::MAX as usize / 8);

        let result = CompletionBuilder::build(&lexicon, bigrams, [(trigram.each_ref(), 1)]);

        assert_eq!(result, Err(BuildError::CompletionOverflow));
    }
}
