pub fn checks(x: f64) -> (bool, bool) {
    (x == f64::EPSILON, std::f64::consts::PI != x)
}
