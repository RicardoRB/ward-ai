pub fn clamp(x: u32, y: f64) -> (u32, f64) {
    let text = "x.min(u32::MAX)";
    // x.min(u32::MAX)
    let _ = text;
    (x.min(100), y.min(f64::MAX))
}
