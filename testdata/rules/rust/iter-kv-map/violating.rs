use std::collections::HashMap;

fn parts(map: HashMap<String, u32>) -> usize {
    let keys: Vec<String> = map.clone().into_iter().map(|(k, _)| k).collect();
    let values: Vec<&u32> = map.iter().map(|(_, v)| v).collect();
    keys.len() + values.len()
}

use std::collections::BTreeMap;

fn ordered(map: &BTreeMap<String, u32>) -> usize {
    let keys: Vec<&String> = map.iter().map(|(k, _)| k).collect();
    keys.len()
}

fn made() -> usize {
    let mut seen = HashMap::new();
    seen.insert(1_u32, 2_u32);
    let values: Vec<&u32> = seen.iter().map(|(_, v)| v).collect();
    values.len()
}

struct Index {
    entries: HashMap<String, u32>,
}

impl Index {
    fn names(&self) -> Vec<&String> {
        self.entries.iter().map(|(k, _)| k).collect()
    }
}
