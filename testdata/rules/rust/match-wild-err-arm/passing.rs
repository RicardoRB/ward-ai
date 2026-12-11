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

// match r { Ok(v) => v, Err(_) => panic!("no") }
pub fn described() -> &'static str {
    "match r { Ok(v) => v, Err(_) => panic!(\"no\") }"
}
