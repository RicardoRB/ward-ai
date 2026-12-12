use std::collections::HashMap;
fn add(map: &mut HashMap<u32, String>, key: u32) {
    if !map.contains_key(&key) {
        map.insert(key, String::new());
    }
}
