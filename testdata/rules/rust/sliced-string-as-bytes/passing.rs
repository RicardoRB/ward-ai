fn head(text: &str) -> &[u8] {
    &text.as_bytes()[1..3]
}

fn item(names: &[String]) -> &[u8] {
    names[0].as_bytes()
}

fn text() -> &'static str {
    "text[1..3].as_bytes()"
}
// text[1..3].as_bytes()
