fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn mixed(a: &str, b: &str) -> bool {
    a.to_ascii_lowercase() == b
}

fn text() -> &'static str {
    "a.to_ascii_lowercase() == b.to_ascii_lowercase()"
}
// a.to_ascii_lowercase() == b.to_ascii_lowercase()
