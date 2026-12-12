//! Three v1 files share a two-word lexicon: "a" (ID 0, count 3) and "cat" (ID 1, count 7).
//! The correction index has no candidates. The completion index records "of cat" five times.
//! Both indexes store the SHA-256 of the entire lexicon, including its counts.
//!
//! Header fields: [version, kind, file bytes, section count].
//! Directory rows: [section ID, file offset, element count, bytes per element].

use crate::Sha256Digest;

pub struct Fixtures;

impl Fixtures {
    // Expected file hashes stay fixed so a change to any fixture byte fails verification.
    pub const LEXICON_DIGEST: Sha256Digest = [
        225, 213, 36, 94, 54, 48, 139, 7, 42, 201, 63, 195, 142, 53, 32, 231, 200, 38, 121, 190,
        197, 101, 48, 111, 175, 86, 103, 102, 210, 16, 60, 122,
    ];
    pub const CORRECTION_DIGEST: Sha256Digest = [
        23, 123, 32, 24, 49, 25, 118, 41, 249, 80, 254, 132, 135, 129, 103, 174, 81, 44, 217, 234,
        2, 148, 95, 187, 248, 177, 60, 254, 252, 38, 0, 41,
    ];
    pub const COMPLETION_DIGEST: Sha256Digest = [
        202, 28, 93, 233, 232, 50, 42, 95, 73, 40, 157, 173, 236, 165, 168, 248, 38, 54, 173, 53,
        114, 41, 47, 195, 255, 25, 63, 41, 188, 227, 95, 63,
    ];

    pub fn lexicon() -> Vec<u8> {
        let mut bytes = Self::header(
            [1, 1, 136, 3],
            [0; 32],
            &[
                [1, 104, 4, 1], // Concatenated words: "a" + "cat"
                [2, 112, 3, 4], // Word boundaries in the string table
                [3, 128, 2, 4], // Unigram counts in lexical ID order
            ],
        );
        bytes.extend_from_slice(b"acat");
        bytes.extend([0; 4]); // Padding
        bytes.extend([0, 1, 4].into_iter().flat_map(u32::to_le_bytes));
        bytes.extend([0; 4]); // Padding
        bytes.extend([3, 7].into_iter().flat_map(u32::to_le_bytes));
        bytes
    }

    pub fn empty_lexicon() -> Vec<u8> {
        let mut bytes = Self::header(
            [1, 1, 112, 3],
            [0; 32],
            &[[1, 104, 0, 1], [2, 104, 1, 4], [3, 112, 0, 4]],
        );
        bytes.extend([0; 8]); // String offset and padding
        bytes
    }

    pub fn correction() -> Vec<u8> {
        let mut bytes = Self::header(
            [1, 2, 232, 9],
            Self::LEXICON_DIGEST,
            &[
                [1, 200, 0, 16], // No edit buckets
                [2, 200, 0, 4],  // No edit postings
                [3, 200, 2, 8],  // One absent phonetic code pair per word
                [4, 216, 0, 8],  // No inverted phonetic buckets
                [5, 216, 0, 4],  // No phonetic postings
                [6, 216, 0, 1],  // Empty misspelling string table
                [7, 216, 1, 4],  // String offsets: [0]
                [8, 224, 1, 4],  // Target list starts: [0]
                [9, 232, 0, 4],  // No targets
            ],
        );
        bytes.extend([0; 16]); // Two absent code pairs
        bytes.extend([0; 8]); // String offset and padding
        bytes.extend([0; 8]); // Target list start and padding
        bytes
    }

    pub fn completion() -> Vec<u8> {
        let mut bytes = Self::header(
            [1, 3, 160, 4],
            Self::LEXICON_DIGEST,
            &[
                [1, 120, 2, 1],  // Anchor "of" (token ID 1)
                [2, 128, 2, 4],  // Anchor byte offsets
                [3, 136, 1, 12], // One single-token context
                [4, 152, 1, 8],  // One continuation: "cat" (lexical ID 1)
            ],
        );
        bytes.extend_from_slice(b"of");
        bytes.extend([0; 6]); // Padding
        bytes.extend([0, 2].into_iter().flat_map(u32::to_le_bytes));
        // No older token, latest token "of", first continuation at index 0.
        bytes.extend([0, 1, 0].into_iter().flat_map(u32::to_le_bytes));
        bytes.extend([0; 4]); // Padding
        bytes.extend([1, 5].into_iter().flat_map(u32::to_le_bytes));
        bytes
    }

    pub fn empty_completion() -> Vec<u8> {
        let mut bytes = Self::header(
            [1, 3, 128, 4],
            Self::LEXICON_DIGEST,
            &[
                [1, 120, 0, 1],
                [2, 120, 1, 4],
                [3, 128, 0, 12],
                [4, 128, 0, 8],
            ],
        );
        bytes.extend([0; 8]); // String offset and padding
        bytes
    }

    pub fn two_contexts() -> Vec<u8> {
        let mut bytes = Self::header(
            [1, 3, 192, 4],
            Self::LEXICON_DIGEST,
            &[
                [1, 120, 6, 1],
                [2, 128, 3, 4],
                [3, 144, 2, 12],
                [4, 168, 3, 8],
            ],
        );
        bytes.extend_from_slice(b"oftime");
        bytes.extend([0; 2]);
        bytes.extend([0, 2, 6].into_iter().flat_map(u32::to_le_bytes));
        bytes.extend([0; 4]);
        // "of" -> a (3), cat (5). "time of" -> cat (2).
        bytes.extend([0, 1, 0, 2, 1, 2].into_iter().flat_map(u32::to_le_bytes));
        bytes.extend([0, 3, 1, 5, 1, 2].into_iter().flat_map(u32::to_le_bytes));
        bytes
    }

    fn header(fields: [u32; 4], digest: Sha256Digest, directory: &[[u32; 4]]) -> Vec<u8> {
        let mut bytes = b"SPELLIDX".to_vec();
        bytes.extend(fields.into_iter().flat_map(u32::to_le_bytes));
        bytes.extend(digest);
        bytes.extend(
            directory
                .iter()
                .flatten()
                .copied()
                .flat_map(u32::to_le_bytes),
        );
        bytes
    }
}
