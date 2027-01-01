use std::collections::HashSet;

fn remember(seen: &mut HashSet<u32>, value: u32) {
    if !seen.contains(&value) {
        seen.insert(value);
    }
}

fn moves(seen: &mut std::collections::HashSet<String>, name: String, other: &str) {
    if !seen.contains(&name) {
        seen.insert(name);
    }
    if !seen.contains(other) {
        seen.insert(name.to_owned());
    }
}
