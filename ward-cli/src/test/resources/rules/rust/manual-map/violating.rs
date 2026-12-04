pub fn first(o: Option<i32>) -> Option<i32> {
    match o {
        Some(x) => Some(x + 1),
        None => None,
    }
}

pub fn second(o: Option<i32>) -> Option<String> {
    match o {
        None => None,
        Some(v) => Some(v.to_string()),
    }
}

pub fn third(o: Option<i32>) -> Option<i32> {
    if let Some(x) = o {
        Some(x * 2)
    } else {
        None
    }
}
