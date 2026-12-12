fn fractional() -> f64 {
    1.5.floor() + 2.25_f64.ceil()
}

fn variable(value: f64) -> f64 {
    value.round()
}

fn text() -> &'static str {
    "1.0.floor()"
}
// 1.0.floor()
