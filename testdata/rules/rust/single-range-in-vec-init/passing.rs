fn build(n: usize) {
    let a: Vec<usize> = (0..n).collect();
    let b = vec![0; n];
    let c = [0..n, 1..n];
    let d = vec![0..n, 1..n];
    let e = [n];
    let text = "vec![0..n]";
    // vec![0..n]
    let _ = (a, b, c, d, e, text);
}
