pub fn good(value: Result<u32, String>) -> Option<u32> {
    match value {
        Ok(v) => Some(v),
        Err(_) => None,
    }
}

pub fn bad(value: Result<u32, String>) -> Option<String> {
    match value {
        Err(e) => Some(e),
        Ok(_) => None,
    }
}
