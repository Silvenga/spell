use crate::framing::LayoutError;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[repr(u32)]
pub enum ArtifactKind {
    Lexicon = 1,
    Correction = 2,
    Completion = 3,
}

impl ArtifactKind {
    const LEGACY_CORRECTION_SECTIONS: usize = 9;

    pub fn widths_for(self, section_count: usize) -> Result<&'static [u32], LayoutError> {
        let widths = self.widths();
        if self == Self::Correction && section_count == Self::LEGACY_CORRECTION_SECTIONS {
            return Ok(&widths[..section_count]);
        }
        if section_count != widths.len() {
            return Err(LayoutError::SectionCount {
                kind: self,
                expected: widths.len(),
                actual: section_count,
            });
        }
        Ok(widths)
    }

    // Bytes per element in v1 section ID order, starting at 1. Integers are u32 unless noted.
    pub fn widths(self) -> &'static [u32] {
        match self {
            Self::Lexicon => &[
                1, // Inventory UTF-8 bytes
                4, // Inventory byte offsets
                4, // Unigram counts by lexical ID
            ],
            Self::Correction => &[
                16, // Edit directory: key (u64), start, r2_end
                4,  // Edit posting lexical IDs
                8,  // Forward phonetic codes: primary and alternate (4 bytes each)
                8,  // Inverted phonetic directory: code (4 bytes), start
                4,  // Phonetic posting lexical IDs
                1,  // Misspelling UTF-8 bytes
                4,  // Misspelling byte offsets
                4,  // Target list starts by misspelling
                4,  // Target lexical IDs
                1,  // Versioned edit model bytes (absent from legacy indexes)
            ],
            Self::Completion => &[
                1,  // Anchor UTF-8 bytes
                4,  // Anchor byte offsets
                12, // Context directory: older token ID, latest token ID, start
                8,  // Continuations: lexical ID, occurrence count
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_using_v1_then_artifact_kinds_should_match_the_contract() {
        assert_eq!(ArtifactKind::Lexicon as u32, 1);
        assert_eq!(ArtifactKind::Correction as u32, 2);
        assert_eq!(ArtifactKind::Completion as u32, 3);
    }
}
