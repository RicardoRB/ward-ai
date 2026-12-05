pub fn changed(o: Option<i32>) -> Option<i32> {
    match o {
        Some(x) => {
            if x > 1 {
                Some(x + 1)
            } else {
                None
            }
        }
        None => None,
    }
}

pub fn other_default(o: Option<i32>) -> Option<i32> {
    match o {
        Some(x) => {
            if x > 1 {
                Some(x)
            } else {
                None
            }
        }
        None => Some(0),
    }
}
