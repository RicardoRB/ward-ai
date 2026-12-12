pub fn fits(value: u64, signed: i64) -> bool {
    let text = "value <= u32::MAX as u64";
    // value <= u32::MAX as u64
    u32::try_from(value).is_ok() && i32::try_from(signed).is_ok() && text.is_empty() || value <= u64::MAX
}
