pub fn first(value: i32) -> i32 {
    if let x = value {
        return x;
    }
    0
}

pub fn pair(value: i32) -> i32 {
    while let (a, _) = (value, value) {
        return a;
    }
    0
}
