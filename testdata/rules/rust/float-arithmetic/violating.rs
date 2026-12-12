pub fn scale(value: f64) -> f64 {
    let half = value * 0.5;
    let shifted = 1.5 + value;
    let mut total = shifted;
    total += 2.0;
    half + total
}
