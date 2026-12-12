fn first(text: &str) -> Option<&str> {
    text.split(':').next()
}

fn second(text: &str) -> Option<&str> {
    text.splitn(2, ':').nth(1)
}

fn text() -> &'static str {
    "text.splitn(2, ':').next()"
}
// text.splitn(2, ':').next()
