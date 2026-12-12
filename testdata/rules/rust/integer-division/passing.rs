pub fn exact(count: u32, value: f64) -> (u32, f64) {
    let ratio = value / 2.0;
    let remainder = count % 2;
    (remainder, ratio)
}

pub fn text() -> &'static str {
    // count / 2
    "count / 2"
}
