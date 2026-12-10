pub fn big() -> u32 {
    1000000
}

pub fn floats() -> (f64, f64, u64, f32, f64, u32, u8, u8) {
    let a = 0.6666666666666666;
    let b = 6.8523015e+5;
    let c = 12345678_u64;
    let d = 1.234567f32;
    let e = 1234567.5_f64;
    let f = 0xdeadbeef;
    let g = 0b10101010101;
    let h = 0o7777777;
    (a, b, c, d, e, f, g, h)
}
