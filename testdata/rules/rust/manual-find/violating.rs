pub fn first_big(items: Vec<u32>) -> Option<u32> {
    for item in items {
        if item > 10 {
            return Some(item);
        }
    }
    None
}

pub fn first_named(names: &[String]) -> Option<&String> {
    for name in names {
        if name.starts_with('a') {
            return Some(name);
        }
    }
    None
}
