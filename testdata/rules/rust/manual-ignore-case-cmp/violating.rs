fn same(a: &str, b: &str) -> bool {
    a.to_ascii_lowercase() == b.to_ascii_lowercase() || a.to_ascii_uppercase() != b.to_ascii_uppercase()
}
