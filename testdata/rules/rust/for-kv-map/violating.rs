use std::collections::{BTreeMap, HashMap};

pub fn values(m: &HashMap<u32, u32>) -> u32 {
    let mut sum = 0;
    for (_, v) in m.iter() {
        sum += v;
    }
    for (k, _) in &*m {
        sum += k;
    }
    let mut sorted = BTreeMap::new();
    sorted.insert(1, 2);
    for (_, v) in &mut sorted {
        sum += v;
    }
    sum
}
