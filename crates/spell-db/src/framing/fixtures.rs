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
        226, 112, 33, 11, 30, 127, 94, 8, 186, 208, 182, 146, 218, 47, 167, 211, 209, 152, 168, 79,
        58, 139, 244, 204, 56, 202, 150, 74, 127, 68, 181, 158,
    ];
    pub const CORRECTION_DIGEST: Sha256Digest = [
        216, 2, 87, 112, 194, 172, 184, 33, 27, 11, 35, 9, 107, 62, 231, 47, 155, 163, 121, 84,
        226, 235, 71, 69, 131, 189, 80, 253, 67, 25, 148, 47,
    ];
    pub const COMPLETION_DIGEST: Sha256Digest = [
        45, 54, 45, 145, 191, 211, 184, 15, 255, 138, 132, 46, 131, 50, 174, 188, 55, 202, 203, 97,
        37, 199, 17, 34, 50, 20, 236, 155, 251, 84, 63, 211,
    ];

    pub fn lexicon() -> Vec<u8> {
        let mut bytes = Self::header(
            [1, 1, 144, 3],
            [0; 32],
            &[
                [1, 112, 4, 1], // Concatenated words: "a" + "cat"
                [2, 120, 3, 4], // Word boundaries in the string table
                [3, 136, 2, 4], // Unigram counts in lexical ID order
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
            [1, 1, 120, 3],
            [0; 32],
            &[[1, 112, 0, 1], [2, 112, 1, 4], [3, 120, 0, 4]],
        );
        bytes.extend([0; 8]); // String offset and padding
        bytes
    }

    pub fn correction() -> Vec<u8> {
        let mut bytes = Self::header(
            [1, 2, 240, 9],
            Self::LEXICON_DIGEST,
            &[
                [1, 208, 0, 16], // No edit buckets
                [2, 208, 0, 4],  // No edit postings
                [3, 208, 2, 8],  // One absent phonetic code pair per word
                [4, 224, 0, 8],  // No inverted phonetic buckets
                [5, 224, 0, 4],  // No phonetic postings
                [6, 224, 0, 1],  // Empty misspelling string table
                [7, 224, 1, 4],  // String offsets: [0]
                [8, 232, 1, 4],  // Target list starts: [0]
                [9, 240, 0, 4],  // No targets
            ],
        );
        bytes.extend([0; 16]); // Two absent code pairs
        bytes.extend([0; 8]); // String offset and padding
        bytes.extend([0; 8]); // Target list start and padding
        bytes
    }

    pub fn completion() -> Vec<u8> {
        let mut bytes = Self::header(
            [1, 3, 168, 4],
            Self::LEXICON_DIGEST,
            &[
                [1, 128, 2, 1],  // Anchor "of" (token ID 1)
                [2, 136, 2, 4],  // Anchor byte offsets
                [3, 144, 1, 12], // One single-token context
                [4, 160, 1, 8],  // One continuation: "cat" (lexical ID 1)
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
            [1, 3, 136, 4],
            Self::LEXICON_DIGEST,
            &[
                [1, 128, 0, 1],
                [2, 128, 1, 4],
                [3, 136, 0, 12],
                [4, 136, 0, 8],
            ],
        );
        bytes.extend([0; 8]); // String offset and padding
        bytes
    }

    pub fn two_contexts() -> Vec<u8> {
        let mut bytes = Self::header(
            [1, 3, 200, 4],
            Self::LEXICON_DIGEST,
            &[
                [1, 128, 6, 1],
                [2, 136, 3, 4],
                [3, 152, 2, 12],
                [4, 176, 3, 8],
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
        bytes.extend(*b"und\0\0\0\0\0");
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
