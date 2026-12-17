fn flops(x: f64, y: f64) -> f64 {
    let a = x.exp_m1();
    let b = x.ln_1p();
    let c = x.cbrt();
    let d = x.hypot(y);
    let e = x.exp() - 2.0;
    let f = (2.0 + x).ln();
    let g = (x * x + y * x).sqrt();
    let note = "x.exp() - 1.0";
    // x.exp() - 1.0
    a + b + c + d + e + f + g + note.len() as f64
}
