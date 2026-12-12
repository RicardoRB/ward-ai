fn near(x: f64, y: f64) -> bool {
    let tolerance = (x - 1.5).abs() < 1e-9;
    let zero = x == 0.0 || x != 0.0 || 0.0 == y || x == 0.00;
    let integer = 1 == 1;
    let ordered = x < 1.5 || x >= 2.5;
    let text = "x == 1.5";
    // x == 1.5
    tolerance && zero && integer && ordered && !text.is_empty()
}
