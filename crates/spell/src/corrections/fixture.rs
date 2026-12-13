use spell_db::{CorrectionBuilder, CorrectionIndex, Lexicon, LexiconBuilder};
use spell_text::LookupKey;

pub struct Fixture {
    inventory: Vec<u8>,
    corrections: Vec<u8>,
}

impl Fixture {
    pub fn new<const N: usize, const M: usize>(
        words: [(&str, u32); N],
        mappings: [(&str, &str); M],
    ) -> Self {
        let entries = words.map(|(word, count)| (LookupKey::new(word), count));
        let inventory =
            LexiconBuilder::build(entries.iter().map(|(key, count)| (key, *count))).unwrap();
        let lexicon = Lexicon::open(&inventory, None).unwrap();
        let pairs = mappings.map(|(query, target)| (LookupKey::new(query), LookupKey::new(target)));
        let corrections =
            CorrectionBuilder::build(&lexicon, pairs.iter().map(|(q, t)| (q, t))).unwrap();
        Self {
            inventory,
            corrections,
        }
    }

    pub fn open(&self) -> (Lexicon<'_>, CorrectionIndex<'_>) {
        let lexicon = Lexicon::open(&self.inventory, None).unwrap();
        let index = CorrectionIndex::open(&lexicon, &self.corrections, None).unwrap();
        (lexicon, index)
    }
}
