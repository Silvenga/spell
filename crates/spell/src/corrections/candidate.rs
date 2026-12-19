use super::{ChannelScore, Distances};
use spell_db::LexicalId;
use std::cmp::Reverse;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    pub id: LexicalId,
    pub distances: Distances,
    pub frequency: u32,
    pub verified_edit: bool,
    pub shared_sound: bool,
    pub mapped: bool,
    pub channel: Option<ChannelScore>,
}

impl Candidate {
    pub fn rank_key(&self) -> (bool, usize, bool, Reverse<u32>, LexicalId) {
        (
            !self.mapped,
            self.distances.full,
            !self.shared_sound,
            Reverse(self.frequency),
            self.id,
        )
    }
}
