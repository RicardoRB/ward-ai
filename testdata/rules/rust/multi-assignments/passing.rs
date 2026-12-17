fn set(mut a: u32, mut b: u32) -> (u32, u32) {
    b = 3;
    a = b;
    let same = a == b;
    (a, b)
}

fn text() -> &'static str {
    "a = b = 3"
}
// a = b = 3
