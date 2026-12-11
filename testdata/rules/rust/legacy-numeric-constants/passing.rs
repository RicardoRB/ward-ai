fn limits() -> (u32, i64, f64) {
    (u32::MAX, i64::MIN, f64::EPSILON)
}

fn pi() -> f64 {
    std::f64::consts::PI
}

fn call(value: u8) -> u8 {
    value.max(1)
}

fn text() -> &'static str {
    "std::u32::MAX u8::max_value()"
}
// std::u32::MAX u8::max_value()
