use crate::completion::Completer;
use crate::corrections::CorrectionSearch;
use crate::query::Query;
use crate::suggestion_ranking::{Selection, SuggestionRanking};
use crate::{BuildError, ExplainedSuggestion, Source, Suggestion, SuggestionResult};
use spell_db::{CompletionIndex, CorrectionIndex, Lexicon};

pub struct Engine {
    lexicon: Lexicon,
    correction: CorrectionIndex,
    completion: CompletionIndex,
}

impl Engine {
    pub const FORMAT_VERSION: u32 = spell_db::FORMAT_VERSION;

    /// Builds an engine. The indexes must be for the supplied lexicon.
    pub fn new(
        lexicon: Vec<u8>,
        correction: Vec<u8>,
        completion: Vec<u8>,
    ) -> Result<Self, BuildError> {
        Self::new_with_cache_capacity(
            lexicon,
            correction,
            completion,
            CompletionIndex::DEFAULT_FIRST_LETTER_CAPACITY,
        )
    }

    /// Pre-rank up to `capacity` global completions per ASCII letter at startup.
    /// Zero disables pre-ranking. Larger requests still search the full prefix range.
    pub fn new_with_cache_capacity(
        lexicon: Vec<u8>,
        correction: Vec<u8>,
        completion: Vec<u8>,
        capacity: usize,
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
        let completion =
            CompletionIndex::open_with_cache_capacity(&lexicon, completion, None, capacity)
                .map_err(|source| BuildError::InvalidCompletionIndex {
                    source: Box::new(source),
                })?;
        Ok(Self {
            lexicon,
            correction,
            completion,
        })
    }

    pub fn language(&self) -> &str {
        self.lexicon.language()
    }

    /// Packed bytes retained for the lexicon, correction, and completion indexes.
    pub fn index_decoded_bytes(&self) -> [usize; 3] {
        [
            self.lexicon.decoded_len(),
            self.correction.decoded_len(),
            self.completion.decoded_len(),
        ]
    }

    pub fn index_sources(&self) -> [(&'static str, &[Source]); 3] {
        [
            ("lexicon", self.lexicon.sources()),
            ("correction", self.correction.sources()),
            ("completion", self.completion.sources()),
        ]
    }

    /// Display labels and counts from the loaded, validated indexes.
    pub fn index_counts(&self) -> [(&'static str, usize); 6] {
        [
            ("Words", self.lexicon.len()),
            (
                "Edit postings",
                self.correction.edit_posting_count() as usize,
            ),
            (
                "Phonetic postings",
                self.correction.phonetic_posting_count() as usize,
            ),
            (
                "Misspelling pairs",
                self.correction.misspelling_pair_count() as usize,
            ),
            ("Contexts", self.completion.context_count() as usize),
            (
                "Continuations",
                self.completion.continuation_count() as usize,
            ),
        ]
    }

    /// Suggests up to `limit` replacements for the entire input. Only the final
    /// word changes. After trailing whitespace, suggestions append a new word.
    /// A zero limit checks spelling without ranking suggestions.
    pub fn suggest(&self, input: &str, limit: usize) -> SuggestionResult {
        self.evaluate(input, limit, |suggestion, _, _| suggestion)
    }

    /// Suggests the same replacements as `suggest`, with ranking evidence for each.
    pub fn explain(&self, input: &str, limit: usize) -> SuggestionResult<ExplainedSuggestion> {
        self.evaluate(input, limit, |suggestion, selection, query| {
            ExplainedSuggestion::new(suggestion, selection, query.anchor())
        })
    }

    fn evaluate<T>(
        &self,
        input: &str,
        limit: usize,
        render: impl Fn(Suggestion, Selection, &Query) -> T,
    ) -> SuggestionResult<T> {
        let Some(query) = Query::parse(input) else {
            return SuggestionResult::no_query();
        };
        let selected = self.rank(&query, limit);
        SuggestionResult::from_query(&query, &self.lexicon, selected, render)
    }

    fn rank(&self, query: &Query, limit: usize) -> Vec<Selection> {
        if limit == 0 {
            return Vec::new();
        }

        let completer = Completer::new(&self.lexicon, &self.completion, query);
        let mut selected: Vec<_> = completer
            .complete(limit)
            .into_iter()
            .map(Selection::Exact)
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
        CompletionBuilder, CompletionError, CorrectionBuilder, CorrectionError, EditModel,
        LexiconBuilder, LexiconError,
    };
    use spell_text::LookupKey;
    use std::error::Error;

    #[test]
    fn when_listed_targets_compete_then_phrase_evidence_should_precede_the_channel_score() {
        let [query, first, second] = ["evalution", "evaluation", "evolution"].map(LookupKey::new);
        let [weak, strong, lone, tied] = ["weak", "strong", "lone", "tied"].map(LookupKey::new);
        let [longer, phrase] = ["longer", "phrase"].map(LookupKey::new);
        let bytes = LexiconBuilder::build([(&first, 500), (&second, 1)]).unwrap();
        let lexicon = Lexicon::open(bytes.clone(), None).unwrap();
        let phrases = CompletionBuilder::build(
            &lexicon,
            [
                ([&weak, &first], 1),
                ([&weak, &second], 2),
                ([&strong, &first], 3),
                ([&strong, &second], 100),
                ([&lone, &second], 1),
                ([&tied, &first], 2),
                ([&tied, &second], 2),
                ([&phrase, &first], 100),
            ],
            [([&longer, &phrase, &second], 1)],
        )
        .unwrap();
        let rates = (0..EditModel::CELLS)
            .map(|i| if EditModel::supported(i) { 0.001 } else { 0.0 })
            .collect();
        let model = EditModel::from_rates(rates).unwrap();

        for targets in [[&first, &second], [&second, &first]] {
            let correction = CorrectionBuilder::build_with_model(
                &lexicon,
                targets.map(|target| (&query, target)),
                &[],
                Some(&model),
            )
            .unwrap();
            let engine = Engine::new(bytes.clone(), correction, phrases.clone()).unwrap();
            for (input, expected) in [
                ("weak evalution", "evolution"),
                ("strong evalution", "evolution"),
                ("lone evalution", "evolution"),
                ("longer phrase evalution", "evolution"),
                ("tied evalution", "evaluation"),
                ("absent evalution", "evaluation"),
            ] {
                let ordinary = engine.suggest(input, 6);
                let explained = engine.explain(input, 6);

                assert_eq!(ordinary.suggestions()[0].word(), expected, "{input}");
                assert_eq!(ordinary.suggestions().len(), 2);
                assert!(
                    ordinary
                        .suggestions()
                        .iter()
                        .map(|s| s.text())
                        .eq(explained.suggestions().iter().map(|s| s.text()))
                );
                assert!(
                    explained.suggestions()[0]
                        .metadata()
                        .iter()
                        .any(|(key, _)| *key == "Contextual score")
                );
            }
        }
    }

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
    fn when_cache_capacity_changes_then_suggestions_and_explanations_should_match_full_ranking() {
        let words = [
            "fan", "fast", "field", "fig", "film", "fin", "fit", "flight", "fly", "for", "four",
            "from",
        ]
        .map(LookupKey::new);
        let bytes = LexiconBuilder::build(words.iter().zip(1..)).unwrap();
        let lexicon = Lexicon::open(bytes.clone(), None).unwrap();
        let correction = CorrectionBuilder::build(&lexicon, []).unwrap();
        let pairs = ["from", "four", "for"].map(|word| ["of", word].map(LookupKey::new));
        let triple = ["time", "of", "for"].map(LookupKey::new);
        let bigrams = pairs.iter().map(|pair| pair.each_ref()).zip(1..);
        let completion =
            CompletionBuilder::build(&lexicon, bigrams, [(triple.each_ref(), 1)]).unwrap();
        let [uncached, five] = [0, 5].map(|capacity| {
            Engine::new_with_cache_capacity(
                bytes.clone(),
                correction.clone(),
                completion.clone(),
                capacity,
            )
            .unwrap()
        });
        let default = Engine::new(bytes, correction, completion).unwrap();

        for input in ["f", "of f", "Time of F"] {
            for limit in [0, 1, 5, 6, 7, 10, 11] {
                let suggestions = uncached.suggest(input, limit);
                let explanations = uncached.explain(input, limit);

                assert_eq!(suggestions.suggestions().len(), limit);
                for engine in [&five, &default] {
                    assert_eq!(engine.suggest(input, limit), suggestions);
                    assert_eq!(engine.explain(input, limit), explanations);
                }
            }
        }
    }

    #[test]
    fn when_exact_tiers_run_out_then_ranking_should_alternate_unique_words_up_to_the_limit() {
        let words = ["flitting", "flits", "flit", "flight", "fit", "flights"].map(LookupKey::new);
        let bytes = LexiconBuilder::build(words.iter().zip([1, 2, 100, 5, 10, 3])).unwrap();
        let lexicon = Lexicon::open(bytes.clone(), None).unwrap();
        let correction = CorrectionBuilder::build(&lexicon, []).unwrap();
        let [time, of] = ["time", "of"].map(LookupKey::new);
        let [flitting, flits, _, flight, _, flights] = words.each_ref();
        let completion = CompletionBuilder::build(
            &lexicon,
            [([&of, flits], 3)],
            [
                ([&time, &of, flitting], 1),
                ([&time, &of, flight], 4),
                ([&time, &of, flights], 2),
            ],
        )
        .unwrap();
        let engine = Engine::new(bytes, correction, completion).unwrap();
        let expected = words.map(|word| format!("time of {}", word.as_str()));

        for limit in [0, 1, 2, 3, 4, 5, 6, 10, usize::MAX] {
            let result = engine.suggest("time of flit", limit);

            assert_eq!(result.spelling(), Spelling::Known);
            assert_eq!(
                result
                    .suggestions()
                    .iter()
                    .map(Suggestion::text)
                    .collect::<Vec<_>>(),
                &expected[..limit.min(expected.len())],
                "limit {limit}"
            );
        }
    }

    #[test]
    fn when_rankings_overlap_then_explanations_should_follow_the_selected_results() {
        let [flix, flight, fix] = ["flix", "flight", "fix"].map(LookupKey::new);
        let bytes = LexiconBuilder::build([(&flix, 1), (&flight, 2), (&fix, 3)]).unwrap();
        let lexicon = Lexicon::open(bytes.clone(), None).unwrap();
        let correction = CorrectionBuilder::build(&lexicon, [(&flix, &flight)]).unwrap();
        let [time, of] = ["time", "of"].map(LookupKey::new);
        let completion =
            CompletionBuilder::build(&lexicon, [], [([&time, &of, &flight], 4)]).unwrap();
        let engine = Engine::new(bytes, correction, completion).unwrap();
        let input = "Time of Flix";

        for limit in [0, 1, 2, 3, 10] {
            let plain = engine.suggest(input, limit);
            let explained = engine.explain(input, limit);

            assert_eq!(explained.spelling(), plain.spelling());
            assert_eq!(explained.edit(), plain.edit());
            assert_eq!(plain.edit().unwrap().original_word(), "Flix");
            assert_eq!(explained.suggestions().len(), plain.suggestions().len());
            for (detail, suggestion) in explained.suggestions().iter().zip(plain.suggestions()) {
                assert_eq!(detail.text(), suggestion.text());
                assert_eq!(detail.word(), suggestion.word());
            }
        }

        let result = engine.explain(input, 3);
        let [exact, fuzzy, conventional] = result.suggestions() else {
            panic!("expected three unique results");
        };
        assert_eq!(exact.metadata()[0], ("Ranking", "Exact prefix".into()));
        assert_eq!(fuzzy.text(), "Time of Flight");
        assert_eq!(fuzzy.word(), "Flight");
        assert_eq!(
            fuzzy.metadata()[0],
            ("Ranking", "Context-aware fuzzy".into())
        );
        assert!(
            fuzzy
                .metadata()
                .contains(&("Mapped misspelling", "true".into()))
        );
        assert!(fuzzy.metadata().contains(&("Context", "time of".into())));
        assert!(fuzzy.metadata().contains(&("Context count", "4".into())));
        assert_eq!(conventional.text(), "Time of Fix");
        assert_eq!(
            conventional.metadata()[0],
            ("Ranking", "Conventional correction".into())
        );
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
            assert_eq!(result.edit().is_some(), input == "Time of ");
            let texts: Vec<_> = result.suggestions().iter().map(Suggestion::text).collect();
            assert_eq!(texts, expected, "{input:?}");
        }
    }

    #[test]
    fn when_context_changes_then_each_result_should_reflect_only_its_own_input() {
        let [history, mystery] = ["history", "mystery"].map(LookupKey::new);
        let bytes = LexiconBuilder::build([(&history, 100), (&mystery, 1)]).unwrap();
        let lexicon = Lexicon::open(bytes.clone(), None).unwrap();
        let correction = CorrectionBuilder::build(&lexicon, []).unwrap();
        let pair = ["murder", "mystery"].map(LookupKey::new);
        let completion = CompletionBuilder::build(&lexicon, [(pair.each_ref(), 5)], []).unwrap();
        let engine = Engine::new(bytes, correction, completion).unwrap();
        let mut input = String::from("Café,  MURDER\tMistory");

        let contextual = engine.suggest(&input, 1);
        input.replace_range(.., "mistory");
        let bare = engine.suggest(&input, 5);
        let repeated = engine.suggest("Café,  MURDER\tMistory", 1);

        assert_eq!(contextual.spelling(), Spelling::Unknown);
        let edit = contextual.edit().unwrap();
        assert_eq!(edit.input(), "Café,  MURDER\tMistory");
        assert_eq!(edit.preceding_text(), "Café,  MURDER\t");
        assert_eq!(edit.original_word(), "Mistory");
        let [suggestion] = contextual.suggestions() else {
            panic!("expected one suggestion")
        };
        assert_eq!(suggestion.text(), "Café,  MURDER\tMystery");
        assert_eq!(suggestion.word(), "Mystery");
        let words: Vec<_> = bare.suggestions().iter().map(Suggestion::word).collect();
        assert_eq!(words, ["history", "mystery"]);
        assert_eq!(repeated, contextual);
    }
}
