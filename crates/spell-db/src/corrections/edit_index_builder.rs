use crate::corrections::EditKey;
use crate::{BuildError, LexicalId, Lexicon};

pub struct EditIndexBuilder {
    directory: Vec<u8>,
    postings: Vec<[u8; 4]>,
}

impl EditIndexBuilder {
    pub fn build(lexicon: &Lexicon) -> Result<Self, BuildError> {
        let mut entries = Vec::new();
        for index in 0..lexicon.len() {
            let id = LexicalId::from_index(index);
            let word = lexicon.word(id).expect("ID from this lexicon");
            let keys = EditKey::inventory(word)?;
            if keys.len() > u32::MAX as usize / 4 - entries.len() {
                return Err(BuildError::EditIndexOverflow);
            }
            entries.try_reserve(keys.len())?;
            for (key, depth) in keys {
                entries.push((key, depth == 3, index as u32));
            }
        }
        entries.sort_unstable();

        let mut directory = Vec::new();
        let mut postings = Vec::new();
        postings.try_reserve_exact(entries.len())?;
        for bucket in entries.chunk_by(|left, right| left.0 == right.0) {
            if directory.len() > u32::MAX as usize - 16 {
                return Err(BuildError::EditIndexOverflow);
            }
            let start = postings.len();
            let r2_end = start + bucket.partition_point(|&(_, depth_three, _)| !depth_three);
            directory.try_reserve(16)?;
            directory.extend(bucket[0].0.encoded().to_le_bytes());
            directory.extend((start as u32).to_le_bytes());
            directory.extend((r2_end as u32).to_le_bytes());
            postings.extend(bucket.iter().map(|&(_, _, id)| id.to_le_bytes()));
        }
        Ok(Self {
            directory,
            postings,
        })
    }

    pub fn directory(&self) -> &[u8] {
        &self.directory
    }

    pub fn postings(&self) -> &[u8] {
        self.postings.as_flattened()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LexiconBuilder;
    use crate::corrections::EditSearch;
    use crate::corrections::edit_index::EditIndex;
    use spell_text::LookupKey;

    #[test]
    fn when_depths_share_a_key_then_postings_should_match_exhaustive_subsequence_counts() {
        let words = ["a", "atom", "cat"].map(LookupKey::new);
        let bytes = LexiconBuilder::build(words.iter().map(|word| (word, 0))).unwrap();
        let lexicon = Lexicon::open(&bytes, None).unwrap();
        let targets = words.each_ref().map(|word| lexicon.id(word).unwrap());

        let built = EditIndexBuilder::build(&lexicon).unwrap();
        let index = EditIndex::read(built.directory(), built.postings(), lexicon.len()).unwrap();

        for (query, expected_r2, expected_r3) in [
            ("a", [2, 0, 1], [2, 1, 2]),
            ("atom", [0, 11, 1], [1, 15, 3]),
            ("cat", [1, 1, 7], [2, 3, 8]),
            ("aaa", [1, 0, 1], [2, 1, 2]),
        ] {
            let query = LookupKey::new(query);
            let hits = |search| {
                let ids: Vec<_> = index.postings(&query, search).collect();
                targets.map(|target| ids.iter().filter(|&&id| id == target).count())
            };
            assert_eq!(hits(EditSearch::Correction), expected_r2);
            assert_eq!(hits(EditSearch::WidenedCorrection), expected_r3);
        }
    }

    #[test]
    fn when_a_fuzzy_probe_needs_three_inventory_deletions_then_it_should_read_the_tail() {
        let flights = LookupKey::new("flights");
        let bytes = LexiconBuilder::build([(&flights, 0)]).unwrap();
        let lexicon = Lexicon::open(&bytes, None).unwrap();
        let built = EditIndexBuilder::build(&lexicon).unwrap();
        let index = EditIndex::read(built.directory(), built.postings(), lexicon.len()).unwrap();
        let query = LookupKey::new("flix");

        let hits = index.postings(&query, EditSearch::FuzzyPrefix);

        assert!(hits.eq([lexicon.id(&flights).unwrap(); 4]));
    }
}
