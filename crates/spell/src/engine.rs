use crate::completion::Completer;
use crate::corrections::CorrectionSearch;
use crate::query::Query;
use crate::suggestion_ranking::SuggestionRanking;
use crate::{BuildError, SuggestionResult};
use spell_db::{CompletionIndex, CorrectionIndex, LexicalId, Lexicon};

pub struct Engine {
    lexicon: Lexicon,
    correction: CorrectionIndex,
    completion: CompletionIndex,
}

impl Engine {
    /// Builds an engine. The indexes must be for the supplied lexicon.
    pub fn new(
        lexicon: Vec<u8>,
        correction: Vec<u8>,
        completion: Vec<u8>,
    ) -> Result<Self, BuildError> {
        let lexicon =
            Lexicon::open(lexicon, None).map_err(|source| BuildError::InvalidLexicon {
                source: Box::new(source),
            })?;
        let correction = CorrectionIndex::open(&lexicon, correction, None).map_err(|source| {
            BuildError::InvalidCorrectionIndex {
                source: Box::new(source),
            }
        })?;
        let completion = CompletionIndex::open(&lexicon, completion, None).map_err(|source| {
            BuildError::InvalidCompletionIndex {
                source: Box::new(source),
            }
        })?;
        Ok(Self {
            lexicon,
            correction,
            completion,
        })
    }

    /// Suggests up to `limit` replacements for the entire input. Only the final
    /// word changes. After trailing whitespace, suggestions append a new word.
    /// A zero limit checks spelling without ranking suggestions.
    pub fn suggest(&self, input: &str, limit: usize) -> SuggestionResult {
        let Some(query) = Query::parse(input) else {
            return SuggestionResult::no_query();
        };
        let selected = self.rank(&query, limit);
        SuggestionResult::from_query(&query, &self.lexicon, selected)
    }

    fn rank(&self, query: &Query, limit: usize) -> Vec<LexicalId> {
        if limit == 0 {
            return Vec::new();
        }

        let completer = Completer::new(&self.lexicon, &self.completion, query);
        let mut selected: Vec<_> = completer
            .complete(limit)
            .into_iter()
            .map(|candidate| candidate.id)
            .collect();
        if selected.len() < limit && !query.active().as_str().is_empty() {
            let mut search = CorrectionSearch::new(&self.lexicon, &self.correction, query);
            SuggestionRanking::new(&mut search, &completer).refill(&mut selected, limit);
        }
        selected
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Spelling;
    use spell_db::{
        CompletionBuilder, CompletionError, CorrectionBuilder, CorrectionError, LexiconBuilder,
        LexiconError,
    };
    use spell_text::LookupKey;
    use std::error::Error;

    #[test]
    fn when_both_indexes_match_then_construction_should_succeed() {
        let bytes = LexiconBuilder::build([(&LookupKey::new("flight"), 2)]).unwrap();
        let lexicon = Lexicon::open(bytes.clone(), None).unwrap();
        let correction = CorrectionBuilder::build(&lexicon, []).unwrap();
        let completion = CompletionBuilder::build(&lexicon, [], []).unwrap();

        let result = Engine::new(bytes, correction, completion);

        assert!(result.is_ok());
    }

    #[test]
    fn when_an_artifact_is_truncated_then_construction_should_identify_it_and_preserve_the_cause() {
        let bytes = LexiconBuilder::build([]).unwrap();
        let lexicon = Lexicon::open(bytes.clone(), None).unwrap();
        let correction = CorrectionBuilder::build(&lexicon, []).unwrap();

        let inventory = Engine::new(vec![], vec![], vec![]).err().unwrap();
        let edits = Engine::new(bytes.clone(), vec![], vec![]).err().unwrap();
        let contexts = Engine::new(bytes, correction, vec![]).err().unwrap();

        assert!(matches!(inventory, BuildError::InvalidLexicon { .. }));
        assert!(inventory.source().unwrap().is::<LexiconError>());
        assert!(matches!(edits, BuildError::InvalidCorrectionIndex { .. }));
        assert!(edits.source().unwrap().is::<CorrectionError>());
        assert!(matches!(
            contexts,
            BuildError::InvalidCompletionIndex { .. }
        ));
        assert!(contexts.source().unwrap().is::<CompletionError>());
    }

    #[test]
    fn when_only_frequency_changes_then_construction_should_reject_either_stale_index() {
        let word = LookupKey::new("flight");
        let old = Lexicon::open(LexiconBuilder::build([(&word, 1)]).unwrap(), None).unwrap();
        let bytes = LexiconBuilder::build([(&word, 2)]).unwrap();
        let current = Lexicon::open(bytes.clone(), None).unwrap();
        let old_correction = CorrectionBuilder::build(&old, []).unwrap();
        let old_completion = CompletionBuilder::build(&old, [], []).unwrap();
        let correction = CorrectionBuilder::build(&current, []).unwrap();

        let edits = Engine::new(bytes.clone(), old_correction, vec![]);
        let contexts = Engine::new(bytes, correction, old_completion);

        assert!(matches!(
            edits,
            Err(BuildError::InvalidCorrectionIndex { .. })
        ));
        assert!(matches!(
            contexts,
            Err(BuildError::InvalidCompletionIndex { .. })
        ));
    }

    #[test]
    fn when_exact_tiers_run_out_then_ranking_should_alternate_unique_words_up_to_the_limit() {
        let words = ["flitting", "flits", "flit", "flight", "fit", "flights"].map(LookupKey::new);
        let bytes = LexiconBuilder::build(words.iter().zip([1, 2, 100, 5, 10, 3])).unwrap();
        let lexicon = Lexicon::open(bytes.clone(), None).unwrap();
        let correction = CorrectionBuilder::build(&lexicon, []).unwrap();
        let of_flits = ["of", "flits"].map(LookupKey::new);
        let triples =
            ["flitting", "flight", "flights"].map(|word| ["time", "of", word].map(LookupKey::new));
        let completion =
            CompletionBuilder::build(&lexicon, [(&of_flits, 3)], triples.iter().zip([1, 4, 2]))
                .unwrap();
        let engine = Engine::new(bytes, correction, completion).unwrap();
        let expected = words.map(|word| format!("time of {}", word.as_str()));

        for limit in [0, 1, 2, 3, 4, 5, 6, 10, usize::MAX] {
            let result = engine.suggest("time of flit", limit);

            assert_eq!(result.spelling(), Spelling::Known);
            assert_eq!(
                result.suggestions(),
                &expected[..limit.min(expected.len())],
                "limit {limit}"
            );
        }
    }

    #[test]
    fn when_there_is_no_active_word_then_only_an_insertion_point_should_offer_suggestions() {
        let bytes = LexiconBuilder::build([(&LookupKey::new("flight"), 2)]).unwrap();
        let lexicon = Lexicon::open(bytes.clone(), None).unwrap();
        let correction = CorrectionBuilder::build(&lexicon, []).unwrap();
        let completion = CompletionBuilder::build(&lexicon, [], []).unwrap();
        let engine = Engine::new(bytes, correction, completion).unwrap();

        for (input, expected) in [
            ("", &[][..]),
            (" \t", &[]),
            ("Time of.", &[]),
            ("Time of ", &["Time of flight"]),
        ] {
            let result = engine.suggest(input, 1);

            assert_eq!(result.spelling(), Spelling::NoWord);
            assert_eq!(result.suggestions(), expected, "{input:?}");
        }
    }

    #[test]
    fn when_context_changes_then_each_result_should_reflect_only_its_own_input() {
        let [history, mystery] = ["history", "mystery"].map(LookupKey::new);
        let bytes = LexiconBuilder::build([(&history, 100), (&mystery, 1)]).unwrap();
        let lexicon = Lexicon::open(bytes.clone(), None).unwrap();
        let correction = CorrectionBuilder::build(&lexicon, []).unwrap();
        let pair = ["murder", "mystery"].map(LookupKey::new);
        let completion = CompletionBuilder::build(&lexicon, [(&pair, 5)], []).unwrap();
        let engine = Engine::new(bytes, correction, completion).unwrap();
        let mut input = String::from("Café,  MURDER\tMistory");

        let contextual = engine.suggest(&input, 1);
        input.replace_range(.., "mistory");
        let bare = engine.suggest(&input, 5);
        let repeated = engine.suggest("Café,  MURDER\tMistory", 1);

        assert_eq!(contextual.spelling(), Spelling::Unknown);
        assert_eq!(contextual.suggestions(), ["Café,  MURDER\tMystery"]);
        assert_eq!(bare.suggestions(), ["history", "mystery"]);
        assert_eq!(repeated, contextual);
    }
}
