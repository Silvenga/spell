use crate::query::Query;
use crate::suggestion_ranking::Selection;
use crate::{Edit, Spelling, Suggestion};
use spell_db::Lexicon;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestionResult<T = Suggestion> {
    spelling: Spelling,
    edit: Option<Edit>,
    suggestions: Vec<T>,
}

impl<T> SuggestionResult<T> {
    pub fn spelling(&self) -> Spelling {
        self.spelling
    }

    /// Present for a valid query, even when no suggestions were requested or found.
    pub fn edit(&self) -> Option<&Edit> {
        self.edit.as_ref()
    }

    /// Ranked replacements for the entire input, including the original preceding text.
    pub fn suggestions(&self) -> &[T] {
        &self.suggestions
    }

    pub(crate) fn no_query() -> Self {
        Self {
            spelling: Spelling::NoWord,
            edit: None,
            suggestions: Vec::new(),
        }
    }

    pub(crate) fn from_query(
        query: &Query,
        lexicon: &Lexicon,
        selected: impl IntoIterator<Item = Selection>,
        render: impl Fn(Suggestion, Selection, &Query) -> T,
    ) -> Self {
        let spelling = if query.active().as_str().is_empty() {
            Spelling::NoWord
        } else if lexicon.contains(query.active()) {
            Spelling::Known
        } else {
            Spelling::Unknown
        };

        let edit = query.edit();
        let suggestions = selected
            .into_iter()
            .map(|selection| {
                let word = lexicon
                    .word(selection.id())
                    .expect("selected ID from the same lexicon");
                render(Suggestion::new(&edit, word), selection, query)
            })
            .collect();

        Self {
            spelling,
            edit: Some(edit),
            suggestions,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::completion::{Candidate, Tier};
    use spell_db::{LexicalId, LexiconBuilder};
    use spell_text::LookupKey;

    #[test]
    fn when_no_words_are_selected_then_spelling_should_still_reflect_the_active_word() {
        let bytes = LexiconBuilder::build([(&LookupKey::new("resume"), 0)]).unwrap();
        let lexicon = Lexicon::open(bytes, None).unwrap();

        for (input, expected) in [
            ("My Résumé", Spelling::Known),
            ("My resme", Spelling::Unknown),
        ] {
            let query = Query::parse(input).unwrap();

            let result = replacements(&query, &lexicon, []);

            assert_eq!(result.spelling(), expected);
            assert_eq!(result.edit().unwrap().input(), input);
            assert!(result.suggestions().is_empty());
        }
    }

    #[test]
    fn when_case_varies_then_ranked_suggestions_should_follow_the_initial() {
        let [flight, filming] = ["flight", "filming"].map(LookupKey::new);
        let bytes = LexiconBuilder::build([(&flight, 1), (&filming, 2)]).unwrap();
        let lexicon = Lexicon::open(bytes, None).unwrap();
        let selected = [&flight, &filming].map(|word| lexicon.id(word).unwrap());
        for (input, expected) in [
            (
                "Café,  time\tof FLÍ",
                ["Café,  time\tof Flight", "Café,  time\tof Filming"],
            ),
            ("fLi", ["flight", "filming"]),
        ] {
            let query = Query::parse(input).unwrap();

            let result = replacements(&query, &lexicon, selected);

            assert_eq!(result.spelling(), Spelling::Unknown);
            assert!(
                result
                    .suggestions()
                    .iter()
                    .map(Suggestion::text)
                    .eq(expected)
            );
        }
    }

    #[test]
    fn when_input_ends_in_whitespace_then_suggestions_should_append_a_word() {
        let flight = LookupKey::new("flight");
        let bytes = LexiconBuilder::build([(&flight, 1)]).unwrap();
        let lexicon = Lexicon::open(bytes, None).unwrap();
        let query = Query::parse("Time of \t").unwrap();

        let result = replacements(&query, &lexicon, [lexicon.id(&flight).unwrap()]);

        assert_eq!(result.spelling(), Spelling::NoWord);
        let edit = result.edit().unwrap();
        assert_eq!(edit.preceding_text(), "Time of \t");
        assert_eq!(edit.original_word(), "");
        let [suggestion] = result.suggestions() else {
            panic!("expected one suggestion")
        };
        assert_eq!(suggestion.text(), "Time of \tflight");
        assert_eq!(suggestion.word(), "flight");
    }

    fn replacements(
        query: &Query,
        lexicon: &Lexicon,
        ids: impl IntoIterator<Item = LexicalId>,
    ) -> SuggestionResult {
        let selected = ids.into_iter().map(|id| {
            Selection::Exact(Candidate {
                id,
                tier: Tier::Global,
                frequency: lexicon.frequency(id).unwrap(),
            })
        });
        SuggestionResult::from_query(query, lexicon, selected, |suggestion, _, _| suggestion)
    }
}
