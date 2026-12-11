fn magnitude(delta: i32, other: i64) -> (u32, u64) {
    let a = delta.abs() as u32;
    let b = other.abs() as u64;
    (a, b)
}
