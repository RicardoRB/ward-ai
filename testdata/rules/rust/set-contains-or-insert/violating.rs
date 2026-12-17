use std::collections::HashSet;

fn remember(seen: &mut HashSet<u32>, value: u32) {
    if !seen.contains(&value) {
        seen.insert(value);
    }
}
