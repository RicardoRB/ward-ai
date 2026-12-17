fn ascii(text: &str) -> bool {
    text.is_ascii()
}

fn digits(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_digit())
}

fn other(text: &str, other: char) -> bool {
    text.chars().all(|c| other.is_ascii())
}

fn text() -> &'static str {
    "text.chars().all(|c| c.is_ascii())"
}
// text.chars().all(|c| c.is_ascii())
