fn clamp(x: i32, y: u32) -> (i32, u32) {
    (x.max(10).min(5), y.min(3).max(8))
}
