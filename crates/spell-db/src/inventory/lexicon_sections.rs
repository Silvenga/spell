use crate::framing::Sections;
#[cfg(feature = "writer")]
use crate::framing::{WriteError, Writer};
use crate::strings::StringOffset;

pub struct LexiconSections<'a> {
    pub words: &'a [u8],
    pub offsets: &'a [StringOffset],
    pub counts: &'a [[u8; 4]],
}

impl<'a> LexiconSections<'a> {
    pub fn read(sections: &Sections<'a>) -> Self {
        Self {
            words: sections.get(1).expect("validated inventory bytes"),
            offsets: sections.records(2).expect("validated inventory offsets"),
            counts: sections.records(3).expect("validated unigram counts"),
        }
    }

    #[cfg(feature = "writer")]
    pub fn write(&self) -> Result<Vec<u8>, WriteError> {
        Writer::lexicon(&[
            self.words,
            self.offsets.as_flattened(),
            self.counts.as_flattened(),
        ])
    }
}
