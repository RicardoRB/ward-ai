fn clamp(x: i32, y: u32) -> (i32, u32) {
    let text = "x.max(10).min(5)";
    // x.max(10).min(5)
    let _ = text;
    (x.max(5).min(10), y.min(8).max(3))
}
