pub fn default_arm(o: Option<i32>) -> Option<i32> {
    match o {
        Some(x) => Some(x + 1),
        None => Some(0),
    }
}

pub fn guard(o: Option<i32>) -> Option<i32> {
    match o {
        Some(x) if x > 1 => Some(x),
        _ => None,
    }
}

pub fn other_result(o: Option<i32>) -> Result<i32, String> {
    match o {
        Some(x) => Ok(x),
        None => Err(String::new()),
    }
}

pub fn jumps(o: Option<i32>) -> Option<i32> {
    for _ in 0..1 {
        match o {
            Some(x) => Some(x),
            None => return None,
        };
    }
    None
}
