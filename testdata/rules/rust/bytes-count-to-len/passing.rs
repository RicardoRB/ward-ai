fn size(text: &str) -> usize {
    text.len()
}

fn zeros(text: &str) -> usize {
    text.bytes().filter(|b| *b == 0).count()
}

fn text() -> &'static str {
    "s.bytes().count()"
}
// s.bytes().count()
