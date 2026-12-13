mod candidate;
mod correction_search;
#[cfg(test)]
mod fixture;
mod osa_distance;

use candidate::Candidate;
#[cfg_attr(
    not(test),
    expect(
        unused_imports,
        reason = "The engine in spell-k8i.9 will call CorrectionSearch"
    )
)]
pub use correction_search::CorrectionSearch;
#[cfg(test)]
use fixture::Fixture;
use osa_distance::OsaDistance;
