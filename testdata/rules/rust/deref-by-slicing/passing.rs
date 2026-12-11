fn whole(text: &String) -> &str {
    text
}

fn part(text: &String) -> &str {
    &text[1..]
}

fn text() -> &'static str {
    "&text[..]"
}
// &text[..]
