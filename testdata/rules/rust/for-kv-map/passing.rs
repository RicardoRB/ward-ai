use std::collections::HashMap;

pub fn values(m: &HashMap<u32, u32>) -> u32 {
    let mut sum = 0;
    for v in m.values() {
        sum += v;
    }
    for (k, v) in m {
        sum += k + v;
    }
    sum
}

// for (_, v) in m.iter() {}
pub fn described() -> &'static str {
    "for (_, v) in m.iter() {}"
}
