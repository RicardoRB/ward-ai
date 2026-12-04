pub fn total(v: &[u8]) -> usize {
    let a = (0..10).step_by(0).count();
    let b = (0..10).step_by(0usize).count();
    let c = v.iter().step_by(0_usize).count();
    a + b + c
}
