use crate::edit::Edit;
use crate::spelling::Spelling;
use crate::suggestion::Suggestion;
use serde::Serialize;
use tsify::Tsify;

pub type JsSuggestionResult = <SuggestionResult<'static> as Tsify>::JsType;

#[derive(Serialize, Tsify)]
#[tsify(missing_as_null)]
pub struct SuggestionResult<'a> {
    spelling: Spelling,
    edit: Option<Edit<'a>>,
    suggestions: Vec<Suggestion<'a>>,
}

impl<'a> From<&'a spell::SuggestionResult> for SuggestionResult<'a> {
    fn from(result: &'a spell::SuggestionResult) -> Self {
        let start = result
            .edit()
            .map_or(0, |edit| edit.preceding_text().encode_utf16().count());
        Self {
            spelling: result.spelling().into(),
            edit: result.edit().map(Edit::from),
            suggestions: result
                .suggestions()
                .iter()
                .map(|suggestion| Suggestion::new(suggestion, start))
                .collect(),
        }
    }
}
