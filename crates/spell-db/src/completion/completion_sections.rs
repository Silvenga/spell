#[cfg(feature = "writer")]
use crate::Source;
use crate::completion::{ContextRecordBytes, ContinuationRecordBytes};
use crate::framing::Sections;
#[cfg(feature = "writer")]
use crate::framing::{LexiconFrame, WriteError, Writer};
use crate::strings::StringOffset;

pub struct CompletionSections<'a> {
    pub anchors: &'a [u8],
    pub offsets: &'a [StringOffset],
    pub contexts: &'a [ContextRecordBytes],
    pub continuations: &'a [ContinuationRecordBytes],
}

impl<'a> CompletionSections<'a> {
    pub fn read(sections: &'a Sections) -> Self {
        Self {
            anchors: sections.get(1).expect("validated anchor bytes"),
            offsets: sections.records(2).expect("validated anchor offsets"),
            contexts: sections.records(3).expect("validated contexts"),
            continuations: sections.records(4).expect("validated continuations"),
        }
    }

    #[cfg(feature = "writer")]
    pub fn write(&self, lexicon: &LexiconFrame, sources: &[Source]) -> Result<Vec<u8>, WriteError> {
        Writer::completion(
            lexicon,
            &[
                self.anchors,
                self.offsets.as_flattened(),
                self.contexts.as_flattened(),
                self.continuations.as_flattened(),
            ],
            sources,
        )
    }
}
