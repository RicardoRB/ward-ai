pub fn rotl(x: u32, n: u32) -> u32 {
    (x << n) | (x >> (32 - n))
}

pub fn rotr(x: u32, n: u32) -> u32 {
    (x >> n) | (x << (32 - n))
}
