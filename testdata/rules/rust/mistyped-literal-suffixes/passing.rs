pub fn values() -> (u32, u64, f32, u32, u8) {
    (1_u32, 7_i64 as u64, 2.5_f32, 1_000, 0x1_32)
}

// 1_32 and 2.5_64
pub fn described() -> &'static str {
    "1_32 7_64 2.5_32"
}
