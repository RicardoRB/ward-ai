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

pub fn counted(words: &[&str]) -> usize {
    let mut counts = HashMap::new();
    for word in words {
        *counts.entry(*word).or_insert(0) += 1;
    }
    words.len()
}

pub fn grouped(words: &[&str]) -> usize {
    let mut groups: HashMap<usize, Vec<&str>> = HashMap::new();
    for word in words {
        groups.entry(word.len()).or_default().push(word);
    }
    words.len()
}

pub fn touched(words: &[&str]) -> usize {
    let mut seen = HashMap::new();
    for word in words {
        seen.entry(*word).or_insert(1);
    }
    words.len()
}
