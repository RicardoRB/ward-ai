pub fn bound(x: i32) -> i32 {
    x.clamp(0, 10)
}

pub fn only_max(x: i32) -> i32 {
    x.max(0)
}

pub fn largest(items: &[i32]) -> Option<i32> {
    items.iter().copied().max()
}

// x.max(0).min(10)
pub fn described() -> &'static str {
    "x.max(0).min(10)"
}
