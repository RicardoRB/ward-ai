pub fn read(value: Result<u32, String>) -> u32 {
    match value {
        Ok(v) => v,
        Err(e) => panic!("no value: {e}"),
    }
}

pub fn fallback(value: Result<u32, String>) -> u32 {
    match value {
        Ok(v) => v,
        Err(_) => 0,
    }
}
