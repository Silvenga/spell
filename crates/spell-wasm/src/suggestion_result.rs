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
    #[serde(rename = "engineMs", skip_serializing_if = "Option::is_none")]
    engine_ms: Option<f64>,
}

impl<'a> From<&'a spell::SuggestionResult> for SuggestionResult<'a> {
    fn from(result: &'a spell::SuggestionResult) -> Self {
        Self::new(result, None, |item, start| {
            Suggestion::new(item.text(), item.word(), start, None)
        })
    }
}

impl<'a> SuggestionResult<'a> {
    pub fn explained(
        result: &'a spell::SuggestionResult<spell::ExplainedSuggestion>,
        elapsed: f64,
    ) -> Self {
        Self::new(result, Some(elapsed), |item, start| {
            Suggestion::new(item.text(), item.word(), start, Some(item.metadata()))
        })
    }

    fn new<T>(
        result: &'a spell::SuggestionResult<T>,
        engine_ms: Option<f64>,
        render: impl Fn(&'a T, usize) -> Suggestion<'a>,
    ) -> Self {
        let start = result
            .edit()
            .map_or(0, |edit| edit.preceding_text().encode_utf16().count());
        Self {
            spelling: result.spelling().into(),
            edit: result.edit().map(Edit::from),
            suggestions: result
                .suggestions()
                .iter()
                .map(|suggestion| render(suggestion, start))
                .collect(),
            engine_ms,
        }
    }
}
