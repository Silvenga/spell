pub type EditRecordBytes = [u8; 16];

pub struct EditRecord {
    pub key: u64,
    pub start: u32,
    pub r2_end: u32,
}

impl EditRecord {
    pub fn read(bytes: &EditRecordBytes) -> Self {
        Self {
            key: u64::from_le_bytes(bytes[..8].try_into().unwrap()),
            start: u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
            r2_end: u32::from_le_bytes(bytes[12..].try_into().unwrap()),
        }
    }

    #[cfg(feature = "writer")]
    pub fn to_le_bytes(&self) -> EditRecordBytes {
        let mut bytes = [0; 16];
        bytes[..8].copy_from_slice(&self.key.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.start.to_le_bytes());
        bytes[12..].copy_from_slice(&self.r2_end.to_le_bytes());
        bytes
    }
}
