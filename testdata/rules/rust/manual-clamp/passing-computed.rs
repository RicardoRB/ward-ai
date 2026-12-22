pub fn crossed_sum(x: i32) -> i32 {
    x.max(2 + 3).min(4 - 1)
}

pub fn crossed_float_sum(x: f64) -> f64 {
    x.max(2.0 + 3.0).min(4.0 - 1.0)
}

pub fn crossed_difference(x: f64) -> f64 {
    x.max(5.0 - 2.0).min(2.8)
}

pub fn inverted_bits(x: i32) -> i32 {
    x.max(!5).min(3)
}

pub fn no_number(x: f64) -> f64 {
    x.max(0.0 / 0.0).min(1.0)
}
