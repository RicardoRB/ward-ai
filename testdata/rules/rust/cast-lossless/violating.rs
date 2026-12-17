pub fn widen(small: u8, signed: i16, flag: bool, single: f32) -> (u32, i64, u8, f64, u64) {
    (small as u32, signed as i64, flag as u8, single as f64, small as u64)
}

pub fn widen_size(byte: u8, half: u16) -> (usize, usize) {
    (byte as usize, half as usize)
}

pub fn nested(value: u16) -> u64 {
    (value as u32) as u64
}
