pub fn clamp(x: i32) -> i32 {
    x.clamp(1, 10)
}

pub fn same_direction(x: i32) -> i32 {
    x.max(1).max(10)
}

pub fn variable_bounds(x: i32, lo: i32, hi: i32) -> i32 {
    x.max(lo).min(hi)
}
