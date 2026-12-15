use serde::Serialize;
use tsify::Tsify;

#[derive(Serialize, Tsify)]
pub enum Spelling {
    Known,
    Unknown,
    NoWord,
}

impl From<spell::Spelling> for Spelling {
    fn from(spelling: spell::Spelling) -> Self {
        match spelling {
            spell::Spelling::Known => Self::Known,
            spell::Spelling::Unknown => Self::Unknown,
            spell::Spelling::NoWord => Self::NoWord,
        }
    }
}
