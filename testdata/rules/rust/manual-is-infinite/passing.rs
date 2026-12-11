fn infinite(x: f32, y: f32) -> (bool, bool, bool) {
    let a = x.is_infinite();
    let b = x == f32::INFINITY || y == f32::NEG_INFINITY;
    let c = x == f32::INFINITY && x == f32::NEG_INFINITY;
    let text = "x == f32::INFINITY || x == f32::NEG_INFINITY";
    // x == f32::INFINITY || x == f32::NEG_INFINITY
    let _ = text;
    (a, b, c)
}
