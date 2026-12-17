fn twice(text: &str) -> String {
    text.repeat(2)
}

fn count(text: &str, n: usize) -> String {
    text.repeat(n)
}

fn text() -> &'static str {
    "x.repeat(1)"
}
// x.repeat(1)
