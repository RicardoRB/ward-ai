pub fn limits(small: u8, big: i32, wide: u64) -> bool {
    let a = small == u8::MAX;
    let b = u64::from(small) < u64::MAX;
    let c = big > i32::MIN;
    let d = wide as u128 <= u64::MAX as u128;
    let text = "small > u8::MAX";
    // big < i32::MIN
    a || b || c || d || text.is_empty()
}
