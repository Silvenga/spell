use crate::completion::CompletionError;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct AnchorId(u32);

impl AnchorId {
    pub fn from_index(index: usize) -> Self {
        Self(u32::try_from(index + 1).expect("v1 anchor IDs fit in u32"))
    }

    pub fn value(&self) -> u32 {
        self.0
    }

    pub fn record_use(id: u32, context: usize, used: &mut [bool]) -> Result<Self, CompletionError> {
        if id == 0 || id as usize > used.len() {
            return Err(CompletionError::InvalidAnchor { context, id });
        }
        used[id as usize - 1] = true;
        Ok(Self(id))
    }
}
