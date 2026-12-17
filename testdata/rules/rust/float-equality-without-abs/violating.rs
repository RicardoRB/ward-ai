fn close(a: f64, b: f64, c: f32, d: f32) -> bool {
    let first = (a - b) < f64::EPSILON;
    let second = (c - d) <= std::f32::EPSILON;
    let third = a - b < f64::EPSILON;
    first && second && third
}
