pub fn first(n: i32) -> bool {
    match n {
        1 | 2 | 3 => true,
        _ => false,
    }
}

pub fn second(n: i32) -> bool {
    matches!(n, 4 | 5 | 6 | 7)
}
