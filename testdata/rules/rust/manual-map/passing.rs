pub fn bump(value: Option<u32>) -> Option<u32> {
    value.map(|v| v + 1)
}

pub fn early(value: Option<u32>) -> Option<u32> {
    match value {
        Some(v) => Some(v.checked_add(1)?),
        None => None,
    }
}

pub fn fallback(value: Option<u32>) -> Option<u32> {
    match value {
        Some(v) => Some(v + 1),
        None => Some(0),
    }
}

pub fn identity(value: Option<u32>) -> Option<u32> {
    match value {
        Some(v) => Some(v),
        None => None,
    }
}

// match v { Some(x) => Some(x + 1), None => None }
pub fn described() -> &'static str {
    "match v { Some(x) => Some(x + 1), None => None }"
}
