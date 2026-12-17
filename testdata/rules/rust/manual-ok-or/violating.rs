pub fn need(value: Option<u32>) -> Result<u32, &'static str> {
    match value {
        Some(v) => Ok(v),
        None => Err("missing"),
    }
}
