pub fn borrow(value: &Option<String>) -> Option<&String> {
    value.as_ref()
}

pub fn length(value: &Option<String>) -> Option<usize> {
    match *value {
        None => None,
        Some(ref inner) => Some(inner.len()),
    }
}

pub fn text() -> &'static str {
    // match v { None => None, Some(ref x) => Some(x) }
    "match v { None => None, Some(ref x) => Some(x) }"
}
