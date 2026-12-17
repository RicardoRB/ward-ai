fn describe(value: Option<u32>, text: Option<&str>) -> u32 {
    let a = match value {
        Some(n) if n == 1 => 1,
        _ => 0,
    };
    let b = match text {
        Some(t) if t == "a" => 1,
        _ => 0,
    };
    a + b
}
