use crate::completion::{
    AnchorId, CompletionError, CompletionSections, ContextRecord, ContextRecordBytes,
    ContinuationBucket, ContinuationRecord, ContinuationRecordBytes,
};
use crate::framing::Sections;
use crate::strings::StringTable;
use spell_text::LookupKey;
use std::ops::Range;

#[derive(Debug)]
pub struct ContextIndex<'a> {
    anchors: StringTable<'a>,
    directory: &'a [ContextRecordBytes],
    continuations: &'a [ContinuationRecordBytes],
}

impl<'a> ContextIndex<'a> {
    pub fn new(sections: &'a Sections) -> Self {
        let sections = CompletionSections::read(sections);
        Self {
            anchors: StringTable::new(sections.anchors, sections.offsets),
            directory: sections.contexts,
            continuations: sections.continuations,
        }
    }

    pub fn validate(&self, word_count: usize) -> Result<(), CompletionError> {
        self.anchors.validate()?;
        let mut used = Vec::new();
        used.try_reserve_exact(self.anchors.len())?;
        used.resize(self.anchors.len(), false);

        // Walking backwards makes each validated start the end of the preceding bucket.
        let mut next = None;
        for (context, bytes) in self.directory.iter().enumerate().rev() {
            let record = ContextRecord::read(bytes);
            let older = match record.older {
                0 => None,
                id => Some(AnchorId::record_use(id, context, &mut used)?),
            };
            let latest = AnchorId::record_use(record.latest, context, &mut used)?;
            let key = (older, latest);
            if next.is_some_and(|next| key >= next) {
                return Err(CompletionError::ContextOrder(context));
            }
            next = Some(key);

            let range = self.range(context);
            if range.is_empty() {
                return Err(CompletionError::InvalidBucket(context));
            }
            let mut previous = None;
            for (position, bytes) in (range.start..).zip(&self.continuations[range]) {
                let continuation = ContinuationRecord::read(bytes);
                let id = u32::from_le_bytes(continuation.target);
                if id as usize >= word_count {
                    return Err(CompletionError::InvalidTarget {
                        index: position,
                        id,
                    });
                }
                if previous.is_some_and(|previous| id <= previous) {
                    return Err(CompletionError::TargetOrder(position));
                }
                if continuation.count == 0 {
                    return Err(CompletionError::ZeroCount(position));
                }
                previous = Some(id);
            }
        }
        if self.start(0) != 0 {
            return Err(CompletionError::OrphanContinuations);
        }
        if let Some(position) = used.iter().position(|&seen| !seen) {
            return Err(CompletionError::UnusedAnchor(position + 1));
        }
        Ok(())
    }

    pub fn bucket(
        &self,
        older: Option<&LookupKey>,
        latest: &LookupKey,
    ) -> Option<ContinuationBucket<'a>> {
        let older = match older {
            Some(key) => self.anchor_id(key)?.value(),
            None => 0,
        };
        let latest = self.anchor_id(latest)?.value();
        let position = self
            .directory
            .binary_search_by_key(&(older, latest), |bytes| {
                let context = ContextRecord::read(bytes);
                (context.older, context.latest)
            })
            .ok()?;
        Some(ContinuationBucket {
            records: &self.continuations[self.range(position)],
        })
    }

    fn anchor_id(&self, key: &LookupKey) -> Option<AnchorId> {
        self.anchors.find(key).map(AnchorId::from_index)
    }

    fn start(&self, position: usize) -> usize {
        self.directory
            .get(position)
            .map_or(self.continuations.len(), |bytes| {
                ContextRecord::read(bytes).start as usize
            })
    }

    fn range(&self, position: usize) -> Range<usize> {
        self.start(position)..self.start(position + 1)
    }
}
