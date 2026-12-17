pub fn level(value: Option<u32>) -> u32 {
    match value {
        Some(v) => v,
        None => 7,
    }
}

pub fn text(value: Result<&str, u8>) -> &str {
    match value {
        Ok(t) => t,
        Err(_) => "none",
    }
}
