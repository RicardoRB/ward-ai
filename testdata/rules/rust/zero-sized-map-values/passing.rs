use std::collections::{HashMap, HashSet};

fn seen() -> HashSet<String> {
    HashSet::new()
}

fn named() -> HashMap<String, u8> {
    HashMap::new()
}

fn text() -> &'static str {
    "HashMap<String, ()>"
}
// HashMap<String, ()>
