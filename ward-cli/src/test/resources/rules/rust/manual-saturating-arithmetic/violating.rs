pub fn first(a: u32, b: u32) -> u32 {
    a.checked_add(b).unwrap_or(u32::MAX)
}

pub fn second(a: u32, b: u32) -> u32 {
    a.checked_sub(b).unwrap_or(u32::MIN)
}
