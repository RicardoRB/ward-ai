fn decimal(c: char) -> bool {
    c.is_ascii_digit()
}

fn octal(c: char) -> bool {
    c.is_digit(8)
}

fn dynamic(c: char, radix: u32) -> bool {
    c.is_digit(radix)
}

fn text() -> &'static str {
    "c.is_digit(10)"
}
// c.is_digit(10)
