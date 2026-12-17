fn infinite(x: f32, y: f64) -> (bool, bool) {
    let a = x == f32::INFINITY || x == f32::NEG_INFINITY;
    let b = y == std::f64::NEG_INFINITY || y == std::f64::INFINITY;
    (a, b)
}
