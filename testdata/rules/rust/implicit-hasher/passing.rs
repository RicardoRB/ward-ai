use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::BuildHasher;

pub fn total<S: BuildHasher>(scores: &HashMap<String, u32, S>) -> u32 {
    scores.values().sum()
}

pub fn ordered(scores: &BTreeMap<String, u32>) -> u32 {
    scores.values().sum()
}

fn private(names: HashSet<String>) -> usize {
    names.len()
}

// pub fn total(scores: &HashMap<String, u32>) in a comment
const NOTE: &str = "pub fn total(scores: &HashMap<String, u32>)";
