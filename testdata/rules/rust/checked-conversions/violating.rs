pub fn fits(value: u64, signed: i64) -> bool {
    value <= u32::MAX as u64 && signed >= i32::MIN as i64
}
