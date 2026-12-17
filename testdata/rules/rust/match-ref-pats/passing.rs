enum Kind {
    A,
    B,
}
fn name(kind: &Kind) -> u32 {
    let first = match *kind {
        Kind::A => 1,
        Kind::B => 2,
    };
    let second = match kind {
        &Kind::A => 1,
        Kind::B => 2,
    };
    let note = "match kind { &Kind::A => 1, &Kind::B => 2 }";
    // match kind { &Kind::A => 1, &Kind::B => 2 }
    first + second
}
