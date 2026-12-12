pub fn exact(small: u8) -> f64 {
    let literal = 3 as f64;
    literal + f64::from(small)
}

pub fn text() -> &'static str {
    // count as f64
    "count as f64"
}
