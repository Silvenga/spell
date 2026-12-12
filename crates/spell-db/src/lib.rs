#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Internal framing is consumed by the artifact readers starting in spell-b6z.8"
    )
)]
mod framing;
