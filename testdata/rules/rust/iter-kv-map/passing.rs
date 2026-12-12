use std::collections::HashMap;

fn parts(map: HashMap<String, u32>) -> usize {
    let keys: Vec<&String> = map.keys().collect();
    let pairs: Vec<(&String, u32)> = map.iter().map(|(k, v)| (k, v + 1)).collect();
    let both: Vec<usize> = map.iter().map(|(k, _)| k.len() + 1).collect();
    let note = "map.iter().map(|(k, _)| k)";
    // map.iter().map(|(k, _)| k)
    keys.len() + pairs.len() + both.len() + note.len()
}
