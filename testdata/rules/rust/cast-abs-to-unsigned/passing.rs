fn magnitude(delta: i32, other: i64, ratio: f32) -> (u32, u64, i64) {
    let a = delta.unsigned_abs();
    let b = other.unsigned_abs();
    let c = delta.abs() as i64;
    let _ = ratio;
    let text = "delta.abs() as u32";
    // delta.abs() as u32
    let _ = text;
    (a, b, c)
}
