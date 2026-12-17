pub fn zeros(n: usize) -> Vec<u32> {
    let mut v = Vec::new();
    for _ in 0..n {
        v.push(0);
    }
    v
}
