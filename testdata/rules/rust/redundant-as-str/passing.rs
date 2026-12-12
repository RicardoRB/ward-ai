fn bytes(text: String) -> usize {
    text.as_bytes().len()
}

fn empty(text: String) -> bool {
    text.is_empty()
}

fn upper(text: String) -> String {
    text.as_str().to_uppercase()
}

fn text() -> &'static str {
    "text.as_str().is_empty()"
}
// text.as_str().is_empty()
