use spell_db::LexicalId;
use std::cmp::Reverse;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub id: LexicalId,
    pub tier: Tier,
    pub frequency: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Global,
    OneWord(u32),
    TwoWords(u32),
}

impl Candidate {
    pub fn rank(&self) -> (Reverse<Tier>, Reverse<u32>, LexicalId) {
        (Reverse(self.tier), Reverse(self.frequency), self.id)
    }
}
