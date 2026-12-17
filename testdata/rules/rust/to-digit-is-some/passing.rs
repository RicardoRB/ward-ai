fn digit(c: char) -> bool {
    c.is_digit(10)
}

fn value(c: char) -> Option<u32> {
    c.to_digit(10)
}

fn present(c: char) -> bool {
    c.to_digit(10).is_none()
}

fn text() -> &'static str {
    "c.to_digit(10).is_some()"
}
// c.to_digit(10).is_some()
