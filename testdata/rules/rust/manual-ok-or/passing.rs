pub fn need(value: Option<u32>) -> Result<u32, &'static str> {
    value.ok_or("missing")
}

pub fn lazy(value: Option<u32>) -> Result<u32, String> {
    match value {
        Some(v) => Ok(v),
        None => Err(format!("missing {}", 3)),
    }
}

pub fn changed(value: Option<u32>) -> Result<u32, &'static str> {
    match value {
        Some(v) => Ok(v + 1),
        None => Err("missing"),
    }
}
