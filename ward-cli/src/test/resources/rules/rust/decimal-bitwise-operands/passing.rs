pub fn a(x: u32) -> u32 {
    x & 255
}

pub fn b(x: u32) -> u32 {
    x | 0x0a
}

pub fn c(x: u32) -> u32 {
    x ^ 64
}

pub fn d(x: u32) -> u32 {
    x << 10
}

pub fn e(x: u32) -> u32 {
    x + 10
}

pub fn f(x: u32) -> u32 {
    x & 0b1010
}

pub fn g(x: u32) -> u32 {
    x & 7
}
