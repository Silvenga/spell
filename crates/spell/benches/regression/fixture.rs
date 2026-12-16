use spell_db::{CompletionBuilder, CorrectionBuilder, Lexicon, LexiconBuilder};
use spell_text::LookupKey;
use std::error::Error;

pub struct Fixture;

impl Fixture {
    // Workload, input, expected replacement, one-based rank before limiting.
    pub const CASES: &[(&str, &str, &str, Option<usize>)] = &[
        ("seeds", "desern", "discern", Some(2)),
        ("seeds", "Syncorized", "Synchronized", Some(2)),
        ("seeds", "mistory", "mystery", Some(2)),
        ("seeds", "heigharchy", "hierarchy", Some(1)),
        ("corrections", "teh", "the", Some(1)),
        ("corrections", "strenght", "strength", Some(1)),
        ("corrections", "Résumé", "Resume", Some(1)),
        ("contextual", "medical mistory", "medical history", Some(1)),
        ("contextual", "murder mistory", "murder mystery", Some(1)),
        ("letters", "f", "flight", Some(6)),
        ("letters", "of f", "of flight", Some(2)),
        ("letters", "time of f", "time of flight", Some(1)),
        ("letters", "unknown of f", "unknown of flight", Some(2)),
        ("letters", "time unknown f", "time unknown flight", Some(6)),
        ("longer", "time of flig", "time of flight", Some(1)),
        ("longer", "hier", "hierarchy", Some(1)),
        ("mistyped", "time of fligt", "time of flight", Some(1)),
        ("mistyped", "heighar", "hierarchy", Some(1)),
        ("misses", "quorvex", "quorvexx", None),
        ("misses", "zzzzzzz", "flight", None),
    ];

    pub fn build() -> Result<[Vec<u8>; 3], Box<dyn Error>> {
        let words = [
            ("desert", 50),
            ("discern", 5),
            ("sanforized", 1),
            ("synchronized", 8),
            ("history", 90),
            ("mystery", 20),
            ("hierarchy", 10),
            ("the", 200),
            ("strength", 15),
            ("resume", 8),
            ("for", 150),
            ("from", 120),
            ("first", 100),
            ("four", 80),
            ("field", 70),
            ("flight", 30),
            ("filming", 5),
            ("flights", 4),
            ("flint", 2),
        ]
        .map(|(word, count)| (LookupKey::new(word), count));
        let bytes = LexiconBuilder::build(words.iter().map(|(word, count)| (word, *count)))?;
        let lexicon = Lexicon::open(bytes.clone(), None)?;
        let [query, target] = ["strenght", "strength"].map(LookupKey::new);
        let correction = CorrectionBuilder::build(&lexicon, [(&query, &target)])?;
        let bigrams = [
            (["medical", "history"], 3),
            (["murder", "mystery"], 2),
            (["of", "four"], 6),
            (["of", "flight"], 3),
            (["of", "filming"], 2),
        ]
        .map(|(words, count)| (words.map(LookupKey::new), count));
        let flight = ["time", "of", "flight"].map(LookupKey::new);
        let filming = ["time", "of", "filming"].map(LookupKey::new);
        let completion = CompletionBuilder::build(
            &lexicon,
            bigrams
                .iter()
                .map(|(words, count)| (words.each_ref(), *count)),
            [(flight.each_ref(), 2), (filming.each_ref(), 2)],
        )?;
        Ok([bytes, correction, completion])
    }
}
