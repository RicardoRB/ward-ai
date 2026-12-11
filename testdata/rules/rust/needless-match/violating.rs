pub fn same(value: Option<u32>) -> Option<u32> {
    match value {
        Some(v) => Some(v),
        None => None,
    }
}

pub fn same_result(value: Result<u32, String>) -> Result<u32, String> {
    match value {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}
