use crate::inventory::LexicalId;
use std::ops::Range;

#[derive(Debug, Clone)]
pub struct LexicalRange(Range<usize>);

impl LexicalRange {
    pub fn iter(&self) -> impl ExactSizeIterator<Item = LexicalId> {
        self.0.clone().map(LexicalId::from_index)
    }

    pub fn contains(&self, id: LexicalId) -> bool {
        self.0.contains(&id.index())
    }

    pub(super) fn new(bounds: Range<usize>) -> Self {
        Self(bounds)
    }

    pub(crate) fn bounds(&self) -> &Range<usize> {
        &self.0
    }
}
