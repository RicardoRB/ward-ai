pub fn rotl(x: u32, n: u32) -> u32 {
    x.rotate_left(n)
}

pub fn mix(x: u32, y: u32, n: u32) -> u32 {
    (x << n) | (y >> (32 - n))
}

// (x << n) | (x >> (32 - n))
pub fn described() -> &'static str {
    "(x << n) | (x >> (32 - n))"
}
