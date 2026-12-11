fn zero(value: f32) -> (i32, f64) {
    (value as i32, f64::NAN as f64)
}

fn infinite() -> i32 {
    f32::INFINITY as i32
}

fn text() -> &'static str {
    "f32::NAN as i32"
}
// f32::NAN as i32
