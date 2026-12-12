use crate::completion::{
    CompletionError, CompletionSections, ContextIndex, ContinuationBucket, FirstLetterCache,
    GlobalCandidates,
};
use crate::{Lexicon, Sha256Digest};
use spell_text::LookupKey;

#[derive(Debug)]
pub struct CompletionIndex<'a> {
    contexts: ContextIndex<'a>,
    first_letters: FirstLetterCache,
}

impl<'a> CompletionIndex<'a> {
    pub fn open(
        lexicon: &Lexicon,
        bytes: &'a [u8],
        expected: Option<Sha256Digest>,
    ) -> Result<Self, CompletionError> {
        let frame = lexicon.frame().open_completion(bytes, expected)?;
        let sections = CompletionSections::read(&frame);
        let contexts = ContextIndex::read(
            sections.anchors,
            sections.offsets,
            sections.contexts,
            sections.continuations,
            lexicon.len(),
        )?;
        Ok(Self {
            contexts,
            first_letters: FirstLetterCache::new(lexicon),
        })
    }

    /// Looks up exactly the supplied context. Omit the older word for a one-word context.
    pub fn bucket(
        &self,
        older: Option<&LookupKey>,
        latest: &LookupKey,
    ) -> Option<ContinuationBucket<'a>> {
        self.contexts.bucket(older, latest)
    }

    /// Use the lexicon supplied to `open` and the original request limit, before deduplication.
    pub fn global(
        &self,
        lexicon: &Lexicon,
        prefix: &LookupKey,
        limit: usize,
    ) -> GlobalCandidates<'_> {
        self.first_letters.candidates(lexicon, prefix, limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::Fixtures;

    #[test]
    fn when_opening_the_reference_index_then_only_completion_bytes_should_be_borrowed() {
        let bytes = Fixtures::completion();

        let (index, cat) = {
            let inventory = Fixtures::lexicon();
            let lexicon = Lexicon::open(&inventory, None).unwrap();
            let index =
                CompletionIndex::open(&lexicon, &bytes, Some(Fixtures::COMPLETION_DIGEST)).unwrap();
            (index, lexicon.id(&LookupKey::new("cat")).unwrap())
        };

        let bucket = index.bucket(None, &LookupKey::new("of")).unwrap();
        assert_eq!(bucket.count(cat), Some(5));
    }

    #[test]
    fn when_there_are_no_contexts_then_open_should_accept_empty_sections() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(&inventory, None).unwrap();
        let bytes = Fixtures::empty_completion();

        let index = CompletionIndex::open(&lexicon, &bytes, None).unwrap();

        assert!(index.bucket(None, &LookupKey::new("of")).is_none());
    }

    #[test]
    fn when_a_target_occurs_in_distinct_buckets_then_count_should_use_the_exact_context() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(&inventory, None).unwrap();
        let bytes = Fixtures::two_contexts();
        let index = CompletionIndex::open(&lexicon, &bytes, None).unwrap();
        let time = LookupKey::new("Time");
        let of = LookupKey::new("of");
        let cat = lexicon.id(&LookupKey::new("cat")).unwrap();
        let a = lexicon.id(&LookupKey::new("a")).unwrap();

        let one = index.bucket(None, &of).unwrap();
        let two = index.bucket(Some(&time), &of).unwrap();

        assert_eq!(one.count(cat), Some(5));
        assert_eq!(two.count(cat), Some(2));
        assert_eq!(one.count(a), Some(3));
        assert_eq!(two.count(a), None);
    }

    #[test]
    fn when_a_context_is_missing_then_lookup_should_not_fall_back() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(&inventory, None).unwrap();
        let bytes = Fixtures::two_contexts();
        let index = CompletionIndex::open(&lexicon, &bytes, None).unwrap();
        let of = LookupKey::new("of");
        let unknown = LookupKey::new("quorvex");

        let unknown_older = index.bucket(Some(&unknown), &of);
        let unknown_latest = index.bucket(Some(&of), &unknown);
        let unseen_pair = index.bucket(Some(&of), &of);

        assert!(unknown_older.is_none());
        assert!(unknown_latest.is_none());
        assert!(unseen_pair.is_none());
    }

    #[test]
    fn when_a_record_is_invalid_then_open_should_identify_the_violation() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(&inventory, None).unwrap();
        for (offset, value, expected) in [
            (148, 0, CompletionError::InvalidAnchor { context: 0, id: 0 }),
            (156, 3, CompletionError::InvalidAnchor { context: 1, id: 3 }),
            (156, 1, CompletionError::UnusedAnchor(2)),
            (156, 0, CompletionError::ContextOrder(0)),
            (152, 1, CompletionError::OrphanContinuations),
            (152, 2, CompletionError::InvalidBucket(0)),
            (164, 3, CompletionError::InvalidBucket(1)),
            (164, 4, CompletionError::InvalidBucket(1)),
            (168, 2, CompletionError::InvalidTarget { index: 0, id: 2 }),
            (176, 0, CompletionError::TargetOrder(1)),
            (188, 0, CompletionError::ZeroCount(2)),
        ] {
            let mut bytes = Fixtures::two_contexts();
            bytes[offset] = value;

            let error = CompletionIndex::open(&lexicon, &bytes, None).unwrap_err();

            assert_eq!(error, expected, "byte {offset} changed to {value}");
        }
    }
}
