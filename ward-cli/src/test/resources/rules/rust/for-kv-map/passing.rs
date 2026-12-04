use std::collections::HashMap;

pub fn both(m: &HashMap<i32, i32>) -> i32 {
    let mut s = 0;
    for (k, v) in m {
        s += k * v;
    }
    s
}

pub fn vector_pairs(v: &[(i32, i32)]) -> i32 {
    let mut s = 0;
    for (_, b) in v {
        s += b;
    }
    s
}
