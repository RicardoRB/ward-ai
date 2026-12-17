fn part(text: &str) -> &str {
    &text[1..3]
}

fn whole(text: &str) -> &str {
    std::str::from_utf8(text.as_bytes()).unwrap()
}

fn decode(bytes: &[u8]) -> &str {
    std::str::from_utf8(&bytes[1..3]).unwrap()
}

fn text() -> &'static str {
    "str::from_utf8(&text.as_bytes()[1..3])"
}
// str::from_utf8(&text.as_bytes()[1..3])
