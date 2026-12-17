fn change(text: &str) -> String {
    text.replace("a", "b")
}

fn other(text: &str, from: &str, to: &str) -> String {
    text.replace(from, to)
}

fn text() -> &'static str {
    "text.replace(\"a\", \"a\")"
}
// text.replace("a", "a")
