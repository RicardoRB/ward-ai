fn bind(value: String) -> usize {
    let text = &value;
    text.len()
}

fn nested(value: Option<String>) -> usize {
    let Some(ref text) = value else {
        return 0;
    };
    text.len()
}

fn arg(value: &String) -> usize {
    value.len()
}

fn text() -> &'static str {
    "let ref x = y;"
}
// let ref x = y;
