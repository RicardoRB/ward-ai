use std::io::BufRead;

fn strict(input: impl BufRead) -> std::io::Result<Vec<String>> {
    input.lines().collect()
}

fn split(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

fn text() -> &'static str {
    ".lines().flatten()"
}
// .lines().flatten()
