fn flops(x: f64, y: f64) -> f64 {
    let a = x.exp() - 1.0;
    let b = (1.0 + x).ln();
    let c = (x + 1.0).ln();
    let d = x.powf(1.0 / 3.0);
    let e = (x * x + y * y).sqrt();
    a + b + c + d + e
}
