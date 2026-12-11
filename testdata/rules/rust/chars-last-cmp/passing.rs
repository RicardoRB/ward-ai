fn ends_with_dot(text: &str) -> bool {
    text.chars().next_back() == Some('.')
}

fn last_char(text: &str) -> Option<char> {
    text.chars().last()
}

fn other(text: &str) -> bool {
    text.chars().last().is_some()
}

fn text() -> &'static str {
    "s.chars().last() == Some('.')"
}
// s.chars().last() == Some('.')
