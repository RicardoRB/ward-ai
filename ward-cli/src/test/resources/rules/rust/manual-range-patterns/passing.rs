pub fn gap(n: i32) -> bool {
    match n {
        1 | 2 | 4 => true,
        _ => false,
    }
}

pub fn two(n: i32) -> bool {
    matches!(n, 1 | 2)
}

pub fn range(n: i32) -> bool {
    matches!(n, 1..=3)
}
