use std::collections::HashMap;

fn parts(map: HashMap<String, u32>) -> usize {
    let keys: Vec<String> = map.clone().into_iter().map(|(k, _)| k).collect();
    let values: Vec<&u32> = map.iter().map(|(_, v)| v).collect();
    keys.len() + values.len()
}
