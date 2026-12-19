use crate::Sha256Digest;
use crate::framing::ReadError;
#[cfg(feature = "writer")]
use crate::framing::WriteError;
use sha2::{Digest, Sha256};
use zstd::bulk;
use zstd::zstd_safe::find_frame_compressed_size;

pub struct CompressedIndex<'a> {
    bytes: &'a [u8],
    decoded_len: u32,
}

impl<'a> CompressedIndex<'a> {
    pub const LIMIT: usize = 64 * 1024 * 1024;
    const PREFIX: usize = size_of::<u32>();

    #[cfg(feature = "writer")]
    pub fn encode(packed: &[u8]) -> Result<Vec<u8>, WriteError> {
        if packed.len() > Self::LIMIT {
            return Err(WriteError::TooLarge);
        }
        let capacity = (Self::PREFIX + zstd::compress_bound(packed.len())).min(Self::LIMIT);
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(capacity)?;
        bytes.extend_from_slice(&(packed.len() as u32).to_le_bytes());
        bytes.resize(capacity, 0);
        let written = bulk::compress_to_buffer(packed, &mut bytes[Self::PREFIX..], 19)
            .map_err(|_| WriteError::Compression)?;
        bytes.truncate(Self::PREFIX + written);
        Ok(bytes)
    }

    pub fn new(bytes: &'a [u8]) -> Result<Self, ReadError> {
        let prefix = bytes.first_chunk().ok_or(ReadError::Truncated)?;
        let decoded_len = u32::from_le_bytes(*prefix);
        if bytes.len() > Self::LIMIT || decoded_len as usize > Self::LIMIT {
            return Err(ReadError::TooLarge);
        }
        Ok(Self { bytes, decoded_len })
    }

    pub fn verify_digest(&self, expected: Option<Sha256Digest>) -> Result<Sha256Digest, ReadError> {
        let digest = Sha256::digest(self.bytes).into();
        if expected.is_some_and(|hash| hash != digest) {
            return Err(ReadError::DigestMismatch);
        }
        Ok(digest)
    }

    pub fn decode(self) -> Result<Vec<u8>, ReadError> {
        let frame = &self.bytes[Self::PREFIX..];
        if self.decoded_len == 0 || find_frame_compressed_size(frame) != Ok(frame.len()) {
            return Err(ReadError::InvalidFrame);
        }
        let packed = bulk::decompress(frame, self.decoded_len as usize)
            .map_err(|_| ReadError::InvalidFrame)?;
        if packed.len() != self.decoded_len as usize {
            return Err(ReadError::LengthMismatch {
                expected: self.decoded_len,
                actual: packed.len(),
            });
        }
        Ok(packed)
    }
}

#[cfg(all(test, feature = "writer"))]
mod tests {
    use super::*;

    #[test]
    fn when_encoding_twice_then_files_should_match_and_decode_exactly() {
        let packed = b"SPELLIDX test data";

        let bytes = CompressedIndex::encode(packed).unwrap();
        let decoded = CompressedIndex::new(&bytes).unwrap().decode().unwrap();

        assert_eq!(bytes, CompressedIndex::encode(packed).unwrap());
        assert_eq!(decoded, packed);
    }

    #[test]
    fn when_the_envelope_is_invalid_then_decoding_should_fail() {
        let bytes = CompressedIndex::encode(b"SPELLIDX").unwrap();
        let mut concatenated = bytes.clone();
        concatenated.extend_from_slice(&bytes[4..]);
        concatenated[..4].copy_from_slice(&16_u32.to_le_bytes());

        for invalid in [
            b"SPELLIDX".to_vec(),
            bytes[..bytes.len() - 1].to_vec(),
            [bytes.as_slice(), &[0]].concat(),
            concatenated,
        ] {
            assert!(
                CompressedIndex::new(&invalid)
                    .and_then(CompressedIndex::decode)
                    .is_err()
            );
        }
        for length in [0_u32, 7, 9, u32::MAX] {
            let mut invalid = bytes.clone();
            invalid[..4].copy_from_slice(&length.to_le_bytes());
            assert!(
                CompressedIndex::new(&invalid)
                    .and_then(CompressedIndex::decode)
                    .is_err()
            );
        }
    }

    #[test]
    fn when_a_size_exceeds_the_limit_then_the_codec_should_reject_it() {
        let oversized = vec![0; CompressedIndex::LIMIT + 1];
        let prefix = (oversized.len() as u32).to_le_bytes();

        assert_eq!(
            CompressedIndex::encode(&oversized),
            Err(WriteError::TooLarge)
        );
        for bytes in [oversized.as_slice(), prefix.as_slice()] {
            assert_eq!(CompressedIndex::new(bytes).err(), Some(ReadError::TooLarge));
        }
    }
}
