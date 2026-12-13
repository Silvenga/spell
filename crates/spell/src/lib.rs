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
        unused_imports,
        reason = "The engine API in spell-k8i.9 will consume exact completions"
    )
)]
mod completion;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "The engine in spell-k8i.9 will rank corrections")
)]
mod corrections;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "The engine API in spell-k8i.9 will consume parsed queries"
    )
)]
mod query;
