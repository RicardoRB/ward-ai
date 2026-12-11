fn words(text: &str) -> Vec<&str> {
    text.trim().split_whitespace().collect()
}

fn end(text: &str) -> Vec<&str> {
    text.trim_end().split_ascii_whitespace().collect()
}
