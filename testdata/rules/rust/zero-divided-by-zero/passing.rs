fn nan() -> f64 {
    f64::NAN
}

fn ratio() -> f64 {
    0.0 / 2.0
}

fn other() -> f64 {
    1.0 / 0.0
}

fn text() -> &'static str {
    "0.0 / 0.0"
}
// 0.0 / 0.0
