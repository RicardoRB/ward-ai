pub fn first(o: Option<i32>) -> i32 {
    match o {
        Some(x) => x,
        None => 5,
    }
}

pub fn second(r: Result<i32, String>) -> i32 {
    match r {
        Ok(x) => x,
        Err(_) => 7,
    }
}

pub fn third(o: Option<i32>) -> i32 {
    if let Some(x) = o {
        x
    } else {
        3
    }
}

pub fn fourth(o: Option<i32>) -> i32 {
    match o {
        None => 9,
        Some(x) => x,
    }
}
