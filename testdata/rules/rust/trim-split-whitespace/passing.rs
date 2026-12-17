fn words(text: &str) -> Vec<&str> {
    text.split_whitespace().collect()
}

fn lines(text: &str) -> Vec<&str> {
    text.trim().split(',').collect()
}

fn text() -> &'static str {
    "text.trim().split_whitespace()"
}
// text.trim().split_whitespace()
