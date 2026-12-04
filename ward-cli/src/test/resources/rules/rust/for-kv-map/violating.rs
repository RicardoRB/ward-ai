use std::collections::HashMap;

pub fn values(m: &HashMap<i32, i32>) -> i32 {
    let mut s = 0;
    for (_, v) in m {
        s += v;
    }
    s
}

pub fn keys(m: HashMap<i32, i32>) -> i32 {
    let mut s = 0;
    for (k, _) in &m {
        s += k;
    }
    s
}
