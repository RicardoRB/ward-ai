pub fn ints(x: i32) -> i32 {
    x.max(-5).min(5)
}

pub fn floats(x: f64) -> f64 {
    x.min(1.0).max(0.0)
}

pub fn same(x: u8) -> u8 {
    x.min(4u8).max(4)
}
