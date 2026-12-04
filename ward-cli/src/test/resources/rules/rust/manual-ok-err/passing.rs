pub fn changed(r: Result<i32, String>) -> Option<i32> {
    match r {
        Ok(v) => Some(v + 1),
        Err(_) => None,
    }
}

pub fn fallback(r: Result<i32, String>) -> Option<i32> {
    match r {
        Ok(v) => Some(v),
        Err(_) => Some(0),
    }
}
