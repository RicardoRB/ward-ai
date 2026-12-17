fn decimal(c: char) -> bool {
    c.is_digit(10)
}

fn hex(c: char) -> bool {
    c.is_digit(16)
}
