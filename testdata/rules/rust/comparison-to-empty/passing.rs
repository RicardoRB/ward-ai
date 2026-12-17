fn blank(text: &str, items: &[u32]) -> bool {
    text.is_empty() || items.is_empty()
}

fn other(text: &str) -> bool {
    text == " " || text != "a"
}

fn text() -> &'static str {
    "text == \"\""
}
// text == ""
