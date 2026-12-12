use crate::LexicalId;
use crate::inventory::LexicalIdBytes;

pub type ContinuationRecordBytes = [u8; 8];

pub struct ContinuationRecord {
    pub target: LexicalIdBytes,
    pub count: u32,
}

impl ContinuationRecord {
    pub fn read(bytes: &ContinuationRecordBytes) -> Self {
        Self {
            target: bytes[..4].try_into().unwrap(),
            count: u32::from_le_bytes(bytes[4..].try_into().unwrap()),
        }
    }

    pub fn id(&self) -> LexicalId {
        LexicalId::from_le_bytes(self.target)
    }

    #[cfg(feature = "writer")]
    pub fn to_le_bytes(&self) -> ContinuationRecordBytes {
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&self.target);
        bytes[4..].copy_from_slice(&self.count.to_le_bytes());
        bytes
    }
}
