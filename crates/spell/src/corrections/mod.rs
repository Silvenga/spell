mod candidate;
mod channel;
mod correction_search;
#[cfg(test)]
mod fixture;
mod osa_distance;

pub use candidate::Candidate;
use channel::Channel;
pub use channel::ChannelScore;
pub use correction_search::CorrectionSearch;
#[cfg(test)]
pub use fixture::Fixture;
use osa_distance::{Distances, OsaDistance};
