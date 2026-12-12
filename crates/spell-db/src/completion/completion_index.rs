use crate::completion::{
    CompletionError, ContinuationBucket, ContinuationRecord, FirstLetterCache, GlobalCandidates,
};
use crate::string_table::StringTable;
use crate::{Lexicon, Sha256Digest};
use spell_text::LookupKey;

pub type ContextRecord = [[u8; 4]; 3];

#[derive(Debug)]
pub struct CompletionIndex<'a> {
    anchors: StringTable<'a>,
    contexts: &'a [ContextRecord],
    continuations: &'a [ContinuationRecord],
    first_letters: FirstLetterCache,
}

impl<'a> CompletionIndex<'a> {
    pub fn open(
        lexicon: &Lexicon,
        bytes: &'a [u8],
        expected: Option<Sha256Digest>,
    ) -> Result<Self, CompletionError> {
        let sections = lexicon.frame().open_completion(bytes, expected)?;
        let section = |id| sections.get(id).expect("validated completion section");
        let index = Self {
            anchors: StringTable::read(section(1), section(2))?,
            contexts: Self::records(section(3)),
            continuations: Self::records(section(4)),
            first_letters: FirstLetterCache::new(lexicon),
        };
        index.validate(lexicon.len())?;
        Ok(index)
    }

    /// Looks up exactly the supplied context. Omit the older word for a one-word context.
    pub fn bucket(
        &self,
        older: Option<&LookupKey>,
        latest: &LookupKey,
    ) -> Option<ContinuationBucket<'a>> {
        let older = match older {
            Some(key) => self.anchor_id(key)?.0,
            None => 0,
        };
        let latest = self.anchor_id(latest)?.0;
        let index = self
            .contexts
            .binary_search_by_key(&(older, latest), |[older, latest, _]| {
                (u32::from_le_bytes(*older), u32::from_le_bytes(*latest))
            })
            .ok()?;
        let start = u32::from_le_bytes(self.contexts[index][2]) as usize;
        let end = match self.contexts.get(index + 1) {
            Some(next) => u32::from_le_bytes(next[2]) as usize,
            None => self.continuations.len(),
        };
        Some(ContinuationBucket {
            records: &self.continuations[start..end],
        })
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

    fn anchor_id(&self, key: &LookupKey) -> Option<AnchorId> {
        let position = self.anchors.find(key)?;
        let id = u32::try_from(position + 1).expect("v1 anchor IDs fit in u32");
        Some(AnchorId(id))
    }

    fn records<const N: usize>(bytes: &[u8]) -> &[[[u8; 4]; N]] {
        let (fields, trailing_bytes) = bytes.as_chunks::<4>();
        let (records, trailing_fields) = fields.as_chunks::<N>();
        assert!(
            trailing_bytes.is_empty() && trailing_fields.is_empty(),
            "framing guarantees whole completion records"
        );
        records
    }

    fn validate(&self, inventory_size: usize) -> Result<(), CompletionError> {
        let mut used = Vec::new();
        used.try_reserve_exact(self.anchors.len())?;
        used.resize(self.anchors.len(), false);

        // Walking backwards makes each validated start the end of the preceding bucket.
        let mut end = self.continuations.len();
        let mut next = None;
        for (context, record) in self.contexts.iter().enumerate().rev() {
            let [older, latest, start] = record.map(u32::from_le_bytes);
            let older = match older {
                0 => None,
                id => Some(AnchorId::record_use(id, context, &mut used)?),
            };
            let latest = AnchorId::record_use(latest, context, &mut used)?;
            let key = (older, latest);
            if next.is_some_and(|next| key >= next) {
                return Err(CompletionError::ContextOrder(context));
            }
            next = Some(key);

            let start = start as usize;
            if start >= end {
                return Err(CompletionError::InvalidBucket(context));
            }
            let mut previous = None;
            for (index, continuation) in (start..).zip(&self.continuations[start..end]) {
                let [id, count] = continuation.map(u32::from_le_bytes);
                if id as usize >= inventory_size {
                    return Err(CompletionError::InvalidTarget { index, id });
                }
                if previous.is_some_and(|previous| id <= previous) {
                    return Err(CompletionError::TargetOrder(index));
                }
                if count == 0 {
                    return Err(CompletionError::ZeroCount(index));
                }
                previous = Some(id);
            }
            end = start;
        }
        if end != 0 {
            return Err(CompletionError::OrphanContinuations);
        }
        if let Some(index) = used.iter().position(|&seen| !seen) {
            return Err(CompletionError::UnusedAnchor(index + 1));
        }
        Ok(())
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct AnchorId(u32);

impl AnchorId {
    fn record_use(id: u32, context: usize, used: &mut [bool]) -> Result<Self, CompletionError> {
        if id == 0 || id as usize > used.len() {
            return Err(CompletionError::InvalidAnchor { context, id });
        }
        used[id as usize - 1] = true;
        Ok(Self(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::Fixtures;

    #[test]
    fn when_opening_the_reference_index_then_only_completion_bytes_should_be_borrowed() {
        let bytes = Fixtures::completion();

        let index = {
            let inventory = Fixtures::lexicon();
            let lexicon = Lexicon::open(&inventory, None).unwrap();
            CompletionIndex::open(&lexicon, &bytes, Some(Fixtures::COMPLETION_DIGEST)).unwrap()
        };

        assert_eq!(index.anchors.get(0), Some("of"));
        assert_eq!(index.contexts[0].map(u32::from_le_bytes), [0, 1, 0]);
        assert_eq!(index.continuations[0].map(u32::from_le_bytes), [1, 5]);
    }

    #[test]
    fn when_there_are_no_contexts_then_open_should_accept_empty_sections() {
        let inventory = Fixtures::lexicon();
        let lexicon = Lexicon::open(&inventory, None).unwrap();
        let bytes = Fixtures::empty_completion();

        let index = CompletionIndex::open(&lexicon, &bytes, None).unwrap();

        assert_eq!(index.anchors.len(), 0);
        assert!(index.contexts.is_empty());
        assert!(index.continuations.is_empty());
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
