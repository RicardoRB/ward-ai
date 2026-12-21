use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

fn maps(hash: &HashMap<String, u8>, tree: &BTreeMap<u8, u8>) -> (bool, bool) {
    let a = hash.get("a").is_some();
    let b = tree.get(&1).is_none();
    (a, b)
}

fn sets(hash: &HashSet<u8>, tree: &BTreeSet<u8>) -> bool {
    hash.get(&1).is_some() && tree.get(&2).is_none()
}

fn slice(items: &[u8]) -> bool {
    items.get(2).is_some()
}
