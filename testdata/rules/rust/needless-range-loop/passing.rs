pub fn total(v: &[u32]) -> u32 {
    let mut sum = 0;
    for item in v {
        sum += item;
    }
    sum
}

// for i in 0..v.len() { sum += v[i]; }
pub fn described() -> &'static str {
    "for i in 0..v.len() { sum += v[i]; }"
}
