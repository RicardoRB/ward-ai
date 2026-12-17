pub fn lossy(big: u64, sign: i8, wide: u32, real: f64) -> (u32, u16, f32, usize, f32, u64) {
    (big as u32, sign as u16, wide as f32, wide as usize, real as f32, big as u64)
}

pub fn literal() -> (u64, u64, i64) {
    (1 as u64, 7u8 as u64, -1 as i64)
}

pub const fn constant(small: u8) -> u32 {
    small as u32
}

pub const WIDE: u64 = 3u8 as u64;

pub fn spelled(small: u8) -> u32 {
    u32::from(small)
}

pub fn inferred(small: u8) -> u32 {
    let wide: u32 = small as _;
    wide
}

pub fn pointer(count: usize) -> u64 {
    count as u64
}

pub fn array() -> [u8; 3 as usize] {
    [0; 3 as usize]
}
