pub fn first(r: Result<i32, String>) -> Option<i32> {
    match r {
        Ok(v) => Some(v),
        Err(_) => None,
    }
}

pub fn second(r: Result<i32, String>) -> Option<i32> {
    if let Ok(v) = r {
        Some(v)
    } else {
        None
    }
}

pub fn third(r: Result<i32, String>) -> Option<String> {
    match r {
        Err(e) => Some(e),
        Ok(_) => None,
    }
}
