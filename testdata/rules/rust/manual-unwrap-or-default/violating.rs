pub fn level(value: Option<u32>) -> u32 {
    match value {
        Some(v) => v,
        None => 0,
    }
}

pub fn text(value: Option<String>) -> String {
    match value {
        Some(t) => t,
        None => String::new(),
    }
}
