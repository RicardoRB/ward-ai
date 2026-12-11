pub fn level(value: Option<u32>) -> u32 {
    value.unwrap_or_default()
}

pub fn seven(value: Option<u32>) -> u32 {
    match value {
        Some(v) => v,
        None => 7,
    }
}

pub fn changed(value: Option<u32>) -> u32 {
    match value {
        Some(v) => v + 1,
        None => 0,
    }
}

// match v { Some(x) => x, None => 0 }
pub fn described() -> &'static str {
    "match v { Some(x) => x, None => 0 }"
}
