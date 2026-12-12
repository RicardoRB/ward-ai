use std::collections::HashMap;
fn add(map: &mut HashMap<u32, String>, other: &HashMap<u32, String>, key: u32) {
    map.entry(key).or_default();
    if !other.contains_key(&key) {
        map.insert(key, String::new());
    }
    let note = "if !map.contains_key(&key) { map.insert(key, v); }";
    // if !map.contains_key(&key) { map.insert(key, v); }
    let _ = note;
}
