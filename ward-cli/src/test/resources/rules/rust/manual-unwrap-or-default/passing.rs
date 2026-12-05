pub fn nonzero(o: Option<i32>) -> i32 {
    match o {
        Some(x) => x,
        None => 1,
    }
}

pub fn changed(o: Option<i32>) -> i32 {
    match o {
        Some(x) => x + 1,
        None => 0,
    }
}
