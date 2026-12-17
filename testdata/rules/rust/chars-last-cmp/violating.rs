fn ends_with_dot(text: &str) -> bool {
    text.chars().last() == Some('.')
}

fn not_dot(text: &str) -> bool {
    text.chars().last() != Some('.')
}
