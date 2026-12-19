use crate::completion::{
    CompletionError, ContextIndex, ContinuationBucket, FirstLetterCache, GlobalCandidates,
};
use crate::framing::Sections;
use crate::{Lexicon, Sha256Digest, Source};
use spell_text::LookupKey;

#[derive(Debug)]
pub struct CompletionIndex {
    sections: Sections,
    first_letters: FirstLetterCache,
}

impl CompletionIndex {
    pub const DEFAULT_FIRST_LETTER_CAPACITY: usize = 10;

    pub fn open(
        lexicon: &Lexicon,
        bytes: Vec<u8>,
        expected: Option<Sha256Digest>,
    ) -> Result<Self, CompletionError> {
        Self::open_with_cache_capacity(
            lexicon,
            bytes,
            expected,
            Self::DEFAULT_FIRST_LETTER_CAPACITY,
        )
    }

    /// Cache up to `capacity` ranked IDs per ASCII letter. Zero keeps only the lexical ranges.
    pub fn open_with_cache_capacity(
        lexicon: &Lexicon,
        bytes: Vec<u8>,
        expected: Option<Sha256Digest>,
        capacity: usize,
    ) -> Result<Self, CompletionError> {
        let sections = lexicon.frame().open_completion(bytes, expected)?;
        ContextIndex::new(&sections).validate(lexicon.len())?;
        Ok(Self {
            sections,
            first_letters: FirstLetterCache::new(lexicon, capacity),
        })
    }

    pub fn language(&self) -> &str {
        self.sections.language()
    }

    pub fn decoded_len(&self) -> usize {
        self.sections.decoded_len()
    }

    pub fn sources(&self) -> &[Source] {
        self.sections.sources()
    }

    pub fn context_count(&self) -> u32 {
        self.sections.record_count(3)
    }

    pub fn continuation_count(&self) -> u32 {
        self.sections.record_count(4)
    }

    /// Looks up exactly the supplied context. Omit the older word for a one-word context.
    pub fn bucket(
        &self,
        older: Option<&LookupKey>,
        latest: &LookupKey,
    ) -> Option<ContinuationBucket<'_>> {
        ContextIndex::new(&self.sections).bucket(older, latest)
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
    fn when_the_lexicon_is_dropped_then_completion_buckets_should_remain_queryable() {
        let bytes = Fixtures::completion();

        let (index, cat) = {
            let inventory = Fixtures::lexicon();
            let lexicon = Lexicon::open(inventory, None).unwrap();
            let index =
                CompletionIndex::open(&lexicon, bytes, Some(Fixtures::COMPLETION_DIGEST)).unwrap();
            (index, lexicon.id(&LookupKey::new("cat")).unwrap())
        };

        let bucket = index.bucket(None, &LookupKey::new("of")).unwrap();
        assert_eq!(bucket.count(cat), Some(5));
    }

    #[test]
    fn when_there_are_no_contexts_then_open_should_accept_empty_sections() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let bytes = Fixtures::empty_completion();

        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();

        assert!(index.bucket(None, &LookupKey::new("of")).is_none());
    }

    #[test]
    fn when_a_target_occurs_in_distinct_buckets_then_count_should_use_the_exact_context() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let bytes = Fixtures::two_contexts();
        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();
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
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let bytes = Fixtures::two_contexts();
        let index = CompletionIndex::open(&lexicon, bytes, None).unwrap();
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
        let lexicon = Lexicon::open(inventory, None).unwrap();
        for (offset, value, expected) in [
            (156, 0, CompletionError::InvalidAnchor { context: 0, id: 0 }),
            (164, 3, CompletionError::InvalidAnchor { context: 1, id: 3 }),
            (164, 1, CompletionError::UnusedAnchor(2)),
            (164, 0, CompletionError::ContextOrder(0)),
            (160, 1, CompletionError::OrphanContinuations),
            (160, 2, CompletionError::InvalidBucket(0)),
            (172, 3, CompletionError::InvalidBucket(1)),
            (172, 4, CompletionError::InvalidBucket(1)),
            (176, 2, CompletionError::InvalidTarget { index: 0, id: 2 }),
            (184, 0, CompletionError::TargetOrder(1)),
            (196, 0, CompletionError::ZeroCount(2)),
        ] {
            let mut bytes = Fixtures::decode(&Fixtures::two_contexts());
            bytes[offset] = value;

            let error =
                CompletionIndex::open(&lexicon, Fixtures::encode(&bytes), None).unwrap_err();

            assert_eq!(error, expected, "byte {offset} changed to {value}");
        }
    }
}
