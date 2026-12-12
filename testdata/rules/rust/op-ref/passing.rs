fn same(a: &str, b: &str) -> bool {
    a == b
}

fn one_side(a: &str, b: &str) -> bool {
    &a == b
}

fn text() -> &'static str {
    "&a == &b"
}
// &a == &b
