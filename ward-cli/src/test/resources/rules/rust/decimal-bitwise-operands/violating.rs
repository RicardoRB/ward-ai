pub fn a(x: u32) -> u32 {
    x & 1000
}

pub fn b(mut x: u32) -> u32 {
    x |= 100;
    x
}

pub fn c(x: u32) -> u32 {
    10 ^ x
}

pub fn d(x: u32) -> u32 {
    x & 3_000
}
