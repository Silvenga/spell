use spell_db::LexicalId;
use std::cmp::Reverse;

#[derive(Debug, PartialEq, Eq)]
pub struct Candidate {
    pub id: LexicalId,
    pub distance: usize,
    pub frequency: u32,
    pub verified_edit: bool,
    pub shared_sound: bool,
    pub mapped: bool,
}

impl Candidate {
    pub fn rank_key(&self) -> (bool, usize, bool, Reverse<u32>, LexicalId) {
        (
            !self.mapped,
            self.distance,
            !self.shared_sound,
            Reverse(self.frequency),
            self.id,
        )
    }
}
