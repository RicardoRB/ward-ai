fn limits() -> (u32, i64, f64) {
    (std::u32::MAX, core::i64::MIN, std::f64::EPSILON)
}

fn call() -> u8 {
    u8::max_value()
}

fn other() -> i16 {
    i16::min_value()
}
