fn grow(mut a: u32, b: u32) -> u32 {
    a += b;
    a = a + b;
    a += b + 1;
    a -= b - a;
    a
}

fn text() -> &'static str {
    "a += a + b"
}
// a += a + b
