pub fn other_default(a: u32, b: u32) -> u32 {
    a.checked_add(b).unwrap_or(5)
}

pub fn saturating(a: u32, b: u32) -> u32 {
    a.saturating_add(b)
}
