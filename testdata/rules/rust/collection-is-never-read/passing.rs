use std::collections::HashMap;

pub fn sorted_copy(samples: &[u32]) -> u32 {
    let mut ordered = samples.to_vec();
    ordered.sort();
    ordered[0]
}

pub fn lookup() -> usize {
    let mut seen = HashMap::new();
    seen.insert(1, "one");
    seen.len()
}

pub fn returned() -> Vec<u32> {
    let mut out = Vec::new();
    out.push(1);
    out
}

pub fn passed_on() {
    let mut out = Vec::new();
    out.push(1);
    take(&mut out);
}

fn take(_: &mut Vec<u32>) {}

pub fn result_used() -> bool {
    let mut seen = std::collections::HashSet::new();
    let fresh = seen.insert(1);
    fresh
}

pub fn printed() {
    let mut out = Vec::new();
    out.push(1);
    println!("{out:?}");
}

pub fn counted_then_read(words: &[&str]) -> usize {
    let mut counts = HashMap::new();
    for word in words {
        *counts.entry(*word).or_insert(0) += 1;
    }
    counts.len()
}

pub fn slot_read(words: &[&str]) -> usize {
    let mut counts = HashMap::new();
    for word in words {
        let slot = counts.entry(*word).or_insert(0);
        *slot += 1;
    }
    words.len()
}

pub fn group_read(words: &[&str]) -> usize {
    let mut groups: HashMap<usize, Vec<&str>> = HashMap::new();
    for word in words {
        groups.entry(word.len()).or_default().push(word);
    }
    groups.entry(1).or_default().len()
}
