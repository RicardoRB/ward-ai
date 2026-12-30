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

fn copies(seen: &mut std::collections::HashSet<String>, name: &str, key: &String) {
    if !seen.contains(name) {
        seen.insert(name.to_owned());
    }
    if !seen.contains(key) {
        seen.insert(key.clone());
    }
    if !seen.contains(name) {
        seen.insert(String::from(name));
    }
}
