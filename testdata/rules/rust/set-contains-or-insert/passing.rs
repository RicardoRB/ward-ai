use std::collections::HashSet;

fn remember(seen: &mut HashSet<u32>, other: &mut HashSet<u32>, value: u32) {
    if seen.insert(value) {
        println!("new");
    }
    if !seen.contains(&value) {
        other.insert(value);
    }
    if !seen.contains(&value) {
        seen.insert(value);
    } else {
        println!("known");
    }
    let text = "if !seen.contains(&value) { seen.insert(value); }";
    // if !seen.contains(&value) { seen.insert(value); }
    let _ = text;
}
