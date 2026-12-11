pub fn wrap(n: i32) -> i32 {
    n.rem_euclid(12)
}

pub fn other(n: i32) -> i32 {
    ((n % 12) + 7) % 12
}
