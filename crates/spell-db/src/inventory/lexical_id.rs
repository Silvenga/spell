pub type LexicalIdBytes = [u8; 4];

/// A zero-based word position, meaningful only within its originating lexicon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LexicalId(u32);

impl LexicalId {
    pub(crate) fn from_le_bytes(bytes: LexicalIdBytes) -> Self {
        Self(u32::from_le_bytes(bytes))
    }

    #[cfg(feature = "writer")]
    pub(crate) fn to_le_bytes(self) -> LexicalIdBytes {
        self.0.to_le_bytes()
    }

    pub(super) fn from_index(index: usize) -> Self {
        Self(u32::try_from(index).expect("v1 word positions fit in u32"))
    }

    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}
