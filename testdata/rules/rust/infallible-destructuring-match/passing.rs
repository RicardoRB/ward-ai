struct Wrapper(u32);
fn unwrap(value: Wrapper, other: Option<u32>) -> u32 {
    let Wrapper(inner) = value;
    let doubled = match other {
        Some(x) => x * 2,
        None => 0,
    };
    let note = "let a = match value { Wrapper(x) => x };";
    // let a = match value { Wrapper(x) => x };
    let _ = note;
    inner + doubled
}
