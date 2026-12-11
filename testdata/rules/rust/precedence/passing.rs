pub fn shifts(a: u32, b: u32) -> u32 {
    let x = 1 << (2 + 3);
    let y = (a + b) << 2;
    let z = a << 2;
    x + y + z + (a + b)
}

// 1 << 2 + 3
pub fn described() -> &'static str {
    "1 << 2 + 3"
}
