fn pick(value: Option<u32>, result: Result<u32, u32>) -> (u32, u32) {
    let a = value.map_or_else(|| 3, |v| v);
    let b = result.map_or_else(|e| e + 1, |n| n);
    (a, b)
}
