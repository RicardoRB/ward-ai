fn forms(x: f64, a: f64, b: f64) {
    let one = x.ln_1p();
    let two = (2.0 + x).ln();
    let three = x.exp_m1();
    let four = a.hypot(b);
    let five = (a * b + b * a).sqrt();
}

// (1.0 + x).ln() and x.exp() - 1.0 in a comment
const NOTE: &str = "(1.0 + x).ln() and x.exp() - 1.0";
