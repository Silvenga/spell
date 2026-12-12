pub type PhoneticRecordBytes = [u8; 8];

pub struct PhoneticRecord {
    pub code: [u8; 4],
    pub start: u32,
}

impl PhoneticRecord {
    pub fn read(bytes: &PhoneticRecordBytes) -> Self {
        Self {
            code: bytes[..4].try_into().unwrap(),
            start: u32::from_le_bytes(bytes[4..].try_into().unwrap()),
        }
    }

    #[cfg(feature = "writer")]
    pub fn to_le_bytes(&self) -> PhoneticRecordBytes {
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&self.code);
        bytes[4..].copy_from_slice(&self.start.to_le_bytes());
        bytes
    }
}
