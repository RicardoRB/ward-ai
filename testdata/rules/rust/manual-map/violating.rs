pub fn bump(value: Option<u32>) -> Option<u32> {
    match value {
        Some(v) => Some(v + 1),
        None => None,
    }
}

pub fn name(value: Option<&str>) -> Option<String> {
    match value {
        Some(text) => Some(text.to_uppercase()),
        None => None,
    }
}
