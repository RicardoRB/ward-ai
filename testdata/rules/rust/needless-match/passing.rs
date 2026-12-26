pub fn same(value: Option<u32>) -> Option<u32> {
    value
}

pub fn changed(value: Option<u32>) -> Option<u32> {
    match value {
        Some(v) => Some(v + 1),
        None => Some(0),
    }
}

pub fn wrapped(value: Result<u32, String>) -> Result<u32, usize> {
    match value {
        Ok(v) => Ok(v),
        Err(e) => Err(e.len()),
    }
}

// match v { Some(x) => Some(x), None => None }
pub fn described() -> &'static str {
    "match v { Some(x) => Some(x), None => None }"
}
