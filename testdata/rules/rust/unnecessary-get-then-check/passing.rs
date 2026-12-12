use std::collections::HashMap;

fn has(map: &HashMap<String, u8>, key: &str) -> bool {
    let value = map.get(key).copied();
    let text = "map.get(key).is_some()";
    // map.get(key).is_some()
    let _ = (value, text);
    map.contains_key(key)
}
