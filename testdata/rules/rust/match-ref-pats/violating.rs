enum Kind {
    A,
    B,
}
fn name(kind: &Kind) -> u32 {
    match kind {
        &Kind::A => 1,
        &Kind::B => 2,
    }
}
