use std::collections::{BTreeMap, HashMap};

fn seen() -> HashMap<String, ()> {
    HashMap::new()
}

fn ordered() -> BTreeMap<u32, ()> {
    BTreeMap::new()
}
