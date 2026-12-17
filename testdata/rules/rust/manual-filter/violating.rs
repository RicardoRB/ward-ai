pub fn big(value: Option<u32>) -> Option<u32> {
    match value {
        Some(number) => if number > 10 { Some(number) } else { None },
        None => None,
    }
}

pub fn named(value: Option<String>) -> Option<String> {
    match value {
        Some(text) => if text.is_empty() { None } else { Some(text) },
        None => None,
    }
}
