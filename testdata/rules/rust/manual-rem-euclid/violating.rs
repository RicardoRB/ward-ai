pub fn wrap(n: i32) -> i32 {
    ((n % 12) + 12) % 12
}
