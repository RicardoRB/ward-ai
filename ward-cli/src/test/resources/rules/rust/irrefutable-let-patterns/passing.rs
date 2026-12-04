const LIMIT: i32 = 3;

pub fn first(value: Option<i32>) -> i32 {
    if let Some(x) = value {
        return x;
    }
    0
}

pub fn constant(value: i32) -> bool {
    if let LIMIT = value {
        return true;
    }
    false
}

pub fn count(value: Option<i32>) {
    while let Some(_) = value {
        break;
    }
}
