fn le(a: u32, b: u32) -> bool {
    a <= b
}

fn other(a: u32, b: u32, c: u32) -> bool {
    a == b || a < c
}

fn both(a: u32, b: u32) -> bool {
    a < b && a != b
}

fn text() -> &'static str {
    "a == b || a < b"
}
// a == b || a < b
