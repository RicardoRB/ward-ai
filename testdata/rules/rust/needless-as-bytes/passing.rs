fn size(text: &str) -> usize {
    text.len()
}

fn first(text: &str) -> Option<&u8> {
    text.as_bytes().first()
}

fn blank(text: &str) -> bool {
    text.is_empty()
}

fn text() -> &'static str {
    "s.as_bytes().len()"
}
// s.as_bytes().len()
