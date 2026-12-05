pub fn numbers() -> (i32, u64, f32, f64) {
    let a = 123_i32;
    let b = 7_u64;
    let c = 1.5_f32;
    let d = 2.5_f64;
    (a, b, c, d)
}

pub fn grouped() -> (u32, u64, u128, u32) {
    (1_000_128, 1_000_000, 5_128, 0b1_0)
}
