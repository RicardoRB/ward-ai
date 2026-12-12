pub fn add(a: u32, b: u32) -> u32 {
    a.saturating_add(b)
}

pub fn sub(a: u32, b: u32) -> u32 {
    a.checked_sub(b).unwrap_or(7)
}

// a.checked_add(b).unwrap_or(u32::MAX)
pub fn described() -> &'static str {
    "a.checked_add(b).unwrap_or(u32::MAX)"
}
