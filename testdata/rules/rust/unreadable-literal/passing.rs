pub fn big() -> u32 {
    1_000_000
}

pub fn small() -> (f64, f64, u64, f32, f64, u32, u8, u8) {
    let a = 0.666_666_666;
    let b = 6.852_301_5e+5;
    let c = 12_345_678_u64;
    let d = 1_000;
    let e = 1e100000;
    let f = 0xdead_beef;
    let g = 0b1010_1010;
    let h = 12345;
    let i = 0.12345f32;
    let j = 99999_u64;
    (a, b, c, d as f32, e, f, g, h + i as u8 + j as u8)
}

// 1000000
pub const WARD_1032_IN_A_STRING: &str = r##"1000000"##;
