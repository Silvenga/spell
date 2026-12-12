use crate::completion::{ContinuationRecord, ContinuationRecordBytes};
use crate::{LexicalId, LexicalRange};

/// The continuations of one exact context, ordered by lexical ID.
#[derive(Debug)]
pub struct ContinuationBucket<'a> {
    pub(super) records: &'a [ContinuationRecordBytes],
}

impl<'a> ContinuationBucket<'a> {
    pub fn matches(
        &self,
        range: &LexicalRange,
    ) -> impl ExactSizeIterator<Item = (LexicalId, u32)> + use<'a> {
        let bounds = range.bounds();
        let lower_bound = |bound| {
            self.records
                .partition_point(|bytes| ContinuationRecord::read(bytes).id().index() < bound)
        };
        self.records[lower_bound(bounds.start)..lower_bound(bounds.end)]
            .iter()
            .map(|bytes| {
                let record = ContinuationRecord::read(bytes);
                (record.id(), record.count)
            })
    }

    pub fn count(&self, target: LexicalId) -> Option<u32> {
        let index = self
            .records
            .binary_search_by_key(&target, |bytes| ContinuationRecord::read(bytes).id())
            .ok()?;
        Some(ContinuationRecord::read(&self.records[index]).count)
    }
}

#[cfg(test)]
mod tests {
    use crate::framing::Fixtures;
    use crate::{CompletionIndex, Lexicon};
    use spell_text::LookupKey;

    #[test]
    fn when_filtering_by_prefix_then_matches_should_preserve_lexical_order_and_counts() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(&inventory, None).unwrap();
        let bytes = Fixtures::two_contexts();
        let index = CompletionIndex::open(&lexicon, &bytes, None).unwrap();
        let of = LookupKey::new("of");
        let bucket = index.bucket(None, &of).unwrap();
        let pair = index.bucket(Some(&LookupKey::new("time")), &of).unwrap();
        let a = lexicon.id(&LookupKey::new("a")).unwrap();
        let cat = lexicon.id(&LookupKey::new("cat")).unwrap();

        let all = bucket.matches(&lexicon.prefix_range(&LookupKey::new("")));
        let first = bucket.matches(&lexicon.prefix_range(&LookupKey::new("a")));
        let last = bucket.matches(&lexicon.prefix_range(&LookupKey::new("ca")));
        let gap = bucket.matches(&lexicon.prefix_range(&LookupKey::new("b")));
        let missing = pair.matches(&lexicon.prefix_range(&LookupKey::new("a")));

        assert!(all.eq([(a, 3), (cat, 5)]));
        assert!(first.eq([(a, 3)]));
        assert!(last.eq([(cat, 5)]));
        assert_eq!(gap.len(), 0);
        assert_eq!(missing.len(), 0);
    }
}
