pub fn total(v: &[u8], n: usize) -> usize {
    let a = (0..10).step_by(2).count();
    let b = (0..10).step_by(10).count();
    let c = (0..10).step_by(n).count();
    let d = (0..10).step_by(0x10).count();
    let e = v.iter().skip(0).count();
    a + b + c + d + e
}
