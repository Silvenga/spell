use crate::corrections::{EditRecordBytes, PhoneticCodesBytes, PhoneticRecordBytes, TargetStart};
use crate::framing::Sections;
#[cfg(feature = "writer")]
use crate::framing::{LexiconFrame, WriteError, Writer};
use crate::inventory::LexicalIdBytes;
use crate::strings::StringOffset;

pub struct CorrectionSections<'a> {
    pub edit_directory: &'a [EditRecordBytes],
    pub edit_postings: &'a [LexicalIdBytes],
    pub phonetic_codes: &'a [PhoneticCodesBytes],
    pub phonetic_directory: &'a [PhoneticRecordBytes],
    pub phonetic_postings: &'a [LexicalIdBytes],
    pub misspelling_queries: &'a [u8],
    pub misspelling_offsets: &'a [StringOffset],
    pub target_starts: &'a [TargetStart],
    pub target_ids: &'a [LexicalIdBytes],
}

impl<'a> CorrectionSections<'a> {
    pub fn read(sections: &Sections<'a>) -> Self {
        Self {
            edit_directory: sections.records(1).expect("validated edit directory"),
            edit_postings: sections.records(2).expect("validated edit postings"),
            phonetic_codes: sections.records(3).expect("validated phonetic codes"),
            phonetic_directory: sections.records(4).expect("validated phonetic directory"),
            phonetic_postings: sections.records(5).expect("validated phonetic postings"),
            misspelling_queries: sections.get(6).expect("validated misspelling queries"),
            misspelling_offsets: sections.records(7).expect("validated misspelling offsets"),
            target_starts: sections.records(8).expect("validated target starts"),
            target_ids: sections.records(9).expect("validated target IDs"),
        }
    }

    #[cfg(feature = "writer")]
    pub fn write(&self, lexicon: &LexiconFrame) -> Result<Vec<u8>, WriteError> {
        Writer::correction(
            lexicon,
            &[
                self.edit_directory.as_flattened(),
                self.edit_postings.as_flattened(),
                self.phonetic_codes.as_flattened(),
                self.phonetic_directory.as_flattened(),
                self.phonetic_postings.as_flattened(),
                self.misspelling_queries,
                self.misspelling_offsets.as_flattened(),
                self.target_starts.as_flattened(),
                self.target_ids.as_flattened(),
            ],
        )
    }
}
