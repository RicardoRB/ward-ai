use std::collections::HashMap;

pub fn values(m: &HashMap<u32, u32>) -> u32 {
    let mut sum = 0;
    for (_, v) in m.iter() {
        sum += v;
    }
    for (k, _) in &*m {
        sum += k;
    }
    sum
}
