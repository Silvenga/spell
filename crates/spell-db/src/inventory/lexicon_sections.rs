use crate::framing::{WriteError, Writer};
use crate::strings::StringOffset;

pub struct LexiconSections<'a> {
    pub words: &'a [u8],
    pub offsets: &'a [StringOffset],
    pub counts: &'a [[u8; 4]],
}

impl LexiconSections<'_> {
    pub fn write(&self) -> Result<Vec<u8>, WriteError> {
        Writer::lexicon(&[
            self.words,
            self.offsets.as_flattened(),
            self.counts.as_flattened(),
        ])
    }
}
