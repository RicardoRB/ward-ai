pub fn first(o: Option<i32>) -> i32 {
    match o {
        Some(x) => x,
        None => 0,
    }
}

pub fn second(r: Result<String, i32>) -> String {
    match r {
        Ok(x) => x,
        Err(_) => String::new(),
    }
}

pub fn third(o: Option<Vec<i32>>) -> Vec<i32> {
    if let Some(x) = o {
        x
    } else {
        Vec::new()
    }
}
