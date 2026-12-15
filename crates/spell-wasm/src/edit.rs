use serde::Serialize;
use tsify::Tsify;

#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Edit<'a> {
    input: &'a str,
    preceding_text: &'a str,
    original_word: &'a str,
}

impl<'a> From<&'a spell::Edit> for Edit<'a> {
    fn from(edit: &'a spell::Edit) -> Self {
        Self {
            input: edit.input(),
            preceding_text: edit.preceding_text(),
            original_word: edit.original_word(),
        }
    }
}
