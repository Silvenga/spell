#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "The engine API in spell-k8i.9 will consume query anchors"
    )
)]
mod anchor;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "The engine API in spell-k8i.9 will consume parsed queries"
    )
)]
mod query;

use spell_db as _;
