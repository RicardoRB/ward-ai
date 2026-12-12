pub fn checks(x: f64) -> (bool, bool, bool) {
    let text = "x == f64::EPSILON";
    // x == f64::EPSILON
    let _ = text;
    (x < f64::EPSILON, (x - std::f64::consts::PI).abs() < 1e-9, x == 1.5)
}
