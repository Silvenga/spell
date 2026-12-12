use crate::framing::ReadError;

pub struct ByteReader<'a> {
    remaining: &'a [u8],
}

impl<'a> ByteReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { remaining: bytes }
    }

    pub fn remaining_len(&self) -> usize {
        self.remaining.len()
    }

    pub fn read_u32(&mut self) -> Result<u32, ReadError> {
        Ok(u32::from_le_bytes(self.read_array()?))
    }

    pub fn read_array<const N: usize>(&mut self) -> Result<[u8; N], ReadError> {
        let (value, rest) = self
            .remaining
            .split_first_chunk()
            .ok_or(ReadError::Truncated)?;
        self.remaining = rest;
        Ok(*value)
    }
}
