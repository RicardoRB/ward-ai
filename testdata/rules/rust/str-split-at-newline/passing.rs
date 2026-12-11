fn rows(text: &str) -> Vec<&str> {
    text.lines().collect()
}

fn untrimmed(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

fn commas(text: &str) -> Vec<&str> {
    text.trim().split(',').collect()
}

fn text() -> &'static str {
    "text.trim().split('\\n')"
}
// text.trim().split('\n')
