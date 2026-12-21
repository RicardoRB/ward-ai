pub fn crossed(x: i32) -> i32 {
    x.min(0).max(10)
}

pub fn crossed_floats(x: f64) -> f64 {
    x.max(1.0).min(0.0)
}

pub fn open(x: i32, low: i32, high: i32) -> i32 {
    x.max(low).min(high)
}

pub fn half(x: i32, high: i32) -> i32 {
    x.max(0).min(high)
}

pub fn same_side(x: i32) -> i32 {
    x.max(1).max(10)
}
