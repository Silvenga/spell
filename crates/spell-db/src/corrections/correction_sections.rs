use crate::corrections::{EditRecordBytes, PhoneticCodesBytes, PhoneticRecordBytes, TargetStart};
use crate::framing::{LexiconFrame, WriteError, Writer};
use crate::inventory::LexicalIdBytes;
use crate::strings::StringOffset;
use crate::{EditModel, Source};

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

impl CorrectionSections<'_> {
    pub fn write(
        &self,
        lexicon: &LexiconFrame,
        sources: &[Source],
        model: Option<&EditModel>,
    ) -> Result<Vec<u8>, WriteError> {
        let mut sections = vec![
            self.edit_directory.as_flattened(),
            self.edit_postings.as_flattened(),
            self.phonetic_codes.as_flattened(),
            self.phonetic_directory.as_flattened(),
            self.phonetic_postings.as_flattened(),
            self.misspelling_queries,
            self.misspelling_offsets.as_flattened(),
            self.target_starts.as_flattened(),
            self.target_ids.as_flattened(),
        ];
        let encoded = model.map(EditModel::encode);
        if let Some(bytes) = &encoded {
            sections.push(bytes);
        }
        Writer::correction(lexicon, &sections, sources)
    }
}
