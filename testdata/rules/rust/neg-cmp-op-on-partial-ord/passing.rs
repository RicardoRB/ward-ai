fn later(a: f64, b: f64) -> bool {
    let c = !(a == b);
    let d = a >= b;
    let e = !(a < b && b > 1.0);
    let text = "!(a < b)";
    // !(a < b)
    let _ = text;
    c || d || e
}
