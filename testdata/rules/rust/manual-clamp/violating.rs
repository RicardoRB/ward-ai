pub fn bound(x: i32) -> i32 {
    x.max(0).min(10)
}

pub fn bound_back(x: i32) -> i32 {
    x.min(10).max(0)
}
