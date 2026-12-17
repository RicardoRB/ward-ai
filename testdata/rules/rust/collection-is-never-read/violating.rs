use std::collections::HashMap;

pub fn sorted_copy(samples: &[u32]) -> u32 {
    let mut ordered = samples.to_vec();
    ordered.sort();
    samples.iter().sum()
}

pub fn lookup() -> usize {
    let mut seen = HashMap::new();
    seen.insert(1, "one");
    seen.insert(2, "two");
    3
}
