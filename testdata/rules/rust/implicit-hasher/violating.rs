use std::collections::{HashMap, HashSet};

pub fn total(scores: &HashMap<String, u32>) -> u32 {
    scores.values().sum()
}

pub fn count(names: HashSet<String>) -> usize {
    names.len()
}
