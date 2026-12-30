fn total(a: u32, b: u32) -> u32 {
    a + b
}

fn scale(a: u32) -> u32 {
    let mut value = a;
    value *= 3;
    value / a
}

fn risky(x: u32, y: u32) {
    let _ = x / y;
    let _ = x % 0;
    let _ = x + 1;
    let _ = x * 2;
    let _ = 10 - x;
}
