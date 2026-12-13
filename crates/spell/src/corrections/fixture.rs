use spell_db::{CorrectionBuilder, CorrectionIndex, Lexicon, LexiconBuilder};
use spell_text::LookupKey;

pub struct Fixture {
    lexicon: Lexicon,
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
        let lexicon = Lexicon::open(inventory, None).unwrap();
        let pairs = mappings.map(|(query, target)| (LookupKey::new(query), LookupKey::new(target)));
        let corrections =
            CorrectionBuilder::build(&lexicon, pairs.iter().map(|(q, t)| (q, t))).unwrap();
        Self {
            lexicon,
            corrections,
        }
    }

    pub fn open(self) -> (Lexicon, CorrectionIndex) {
        let index = CorrectionIndex::open(&self.lexicon, self.corrections, None).unwrap();
        (self.lexicon, index)
    }
}
