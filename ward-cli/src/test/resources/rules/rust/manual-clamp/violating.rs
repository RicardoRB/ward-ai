pub fn first(x: i32) -> i32 {
    x.max(1).min(10)
}

pub fn second(x: i32) -> i32 {
    x.min(10).max(1)
}
