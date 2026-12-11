fn ascii(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii())
}

fn not_ascii(text: &str) -> bool {
    text.chars().any(|c| !c.is_ascii())
}
