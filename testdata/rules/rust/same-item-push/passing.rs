pub fn zeros(n: usize) -> Vec<u32> {
    vec![0; n]
}

pub fn counted(n: u32) -> Vec<u32> {
    let mut v = Vec::new();
    for i in 0..n {
        v.push(i);
    }
    v
}

// for _ in 0..n { v.push(0); }
pub fn described() -> &'static str {
    "for _ in 0..n { v.push(0); }"
}
