fn close(a: f64, b: f64, c: f32, d: f32) -> bool {
    let first = (a - b).abs() < f64::EPSILON;
    let second = (c - d).abs() <= f32::EPSILON;
    let third = a - b < 0.5;
    let note = "(a - b) < f64::EPSILON";
    // (a - b) < f64::EPSILON
    first && second && third && note.is_empty()
}
