pub fn wrap(n: i32) -> i32 {
    n.rem_euclid(12)
}

pub fn other(n: i32) -> i32 {
    ((n % 12) + 7) % 12
}

// ((n % 12) + 12) % 12
pub fn described() -> &'static str {
    "((n % 12) + 12) % 12"
}
