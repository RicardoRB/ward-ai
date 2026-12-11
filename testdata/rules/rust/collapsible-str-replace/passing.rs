fn clean(text: &str) -> String {
    text.replace(['a', 'b'], "x")
}

fn different(text: &str) -> String {
    text.replace('a', "x").replace('b', "y")
}

fn text() -> &'static str {
    "text.replace('a', \"x\").replace('b', \"x\")"
}
// text.replace('a', "x").replace('b', "x")
