pub fn add(a: u32, b: u32) -> u32 {
    a.checked_add(b).unwrap_or(u32::MAX)
}

pub fn sub(a: i32, b: i32) -> i32 {
    a.checked_sub(b).unwrap_or(i32::MIN)
}
