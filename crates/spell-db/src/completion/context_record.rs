pub type ContextRecordBytes = [u8; 12];

pub struct ContextRecord {
    pub older: u32,
    pub latest: u32,
    pub start: u32,
}

impl ContextRecord {
    pub fn read(bytes: &ContextRecordBytes) -> Self {
        Self {
            older: u32::from_le_bytes(bytes[..4].try_into().unwrap()),
            latest: u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
            start: u32::from_le_bytes(bytes[8..].try_into().unwrap()),
        }
    }

    #[cfg(feature = "writer")]
    pub fn to_le_bytes(&self) -> ContextRecordBytes {
        let mut bytes = [0; 12];
        bytes[..4].copy_from_slice(&self.older.to_le_bytes());
        bytes[4..8].copy_from_slice(&self.latest.to_le_bytes());
        bytes[8..].copy_from_slice(&self.start.to_le_bytes());
        bytes
    }
}
