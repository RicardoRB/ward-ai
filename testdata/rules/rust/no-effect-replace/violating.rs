fn same(text: &str) -> String {
    text.replace("a", "a")
}

fn same_char(text: &str) -> String {
    text.replace('-', "-")
}

fn same_name(text: &str, pattern: &str) -> String {
    text.replace(pattern, pattern)
}
