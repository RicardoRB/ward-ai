use std::collections::{BTreeSet, HashMap, HashSet};

struct Registry {
    by_id: HashMap<u32, std::cell::Cell<u32>>,
    seen: HashSet<String>,
    ordered: BTreeSet<u64>,
}

// HashMap<Cell<u32>, String> in a comment
const NOTE: &str = "HashMap<Cell<u32>, String>";
