fn take(x: &mut u32) {
    *x += 1;
}

fn shared(x: &&mut u32) -> u32 {
    **x
}

fn text() -> &'static str {
    "&mut &mut u32"
}
// the type &mut &mut u32 in a comment
