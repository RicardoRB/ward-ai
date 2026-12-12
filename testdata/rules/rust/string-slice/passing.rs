pub fn pieces(text: &str, items: &[u8]) -> (Option<&str>, u8, u8) {
    let head = text.get(..3);
    let first = items[0];
    let last = items[items.len() - 1];
    (head, first, last)
}

pub fn text() -> &'static str {
    // &text[..3]
    "&text[..3]"
}
