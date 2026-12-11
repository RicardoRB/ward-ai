fn part(text: &str) -> &str {
    std::str::from_utf8(&text.as_bytes()[1..3]).unwrap()
}

fn tail(text: &str) -> &str {
    str::from_utf8(&text.as_bytes()[2..]).unwrap()
}
