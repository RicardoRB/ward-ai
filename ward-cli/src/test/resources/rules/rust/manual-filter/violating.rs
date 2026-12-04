pub fn first(o: Option<i32>) -> Option<i32> {
    match o {
        Some(x) => {
            if x > 1 {
                Some(x)
            } else {
                None
            }
        }
        None => None,
    }
}

pub fn second(o: Option<i32>) -> Option<i32> {
    if let Some(x) = o {
        if x > 1 {
            Some(x)
        } else {
            None
        }
    } else {
        None
    }
}
