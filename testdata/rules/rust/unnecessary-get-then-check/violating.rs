use std::collections::HashMap;

fn has(map: &HashMap<String, u8>, key: &str) -> (bool, bool) {
    let present = map.get(key).is_some();
    let absent = map.get(key).is_none();
    (present, absent)
}
