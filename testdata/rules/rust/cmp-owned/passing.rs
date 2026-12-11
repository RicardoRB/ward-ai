fn same(text: &str) -> bool {
    text == "a" || text != "b"
}

fn computed(text: &str, other: &str) -> bool {
    text == other.to_string()
}

fn text() -> &'static str {
    "text == \"a\".to_string()"
}
// text == "a".to_string()
