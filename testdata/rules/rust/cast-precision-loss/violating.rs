pub fn ratio(count: u64, big: i64) -> (f64, f32) {
    let wide = count as f64;
    let narrow = big as f32;
    (wide, narrow)
}
