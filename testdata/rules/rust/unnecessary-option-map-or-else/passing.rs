fn pick(value: Option<u32>, result: Result<u32, u32>) -> (u32, u32) {
    let a = value.map_or_else(|| 3, |v| v + 1);
    let b = result.unwrap_or_else(|e| e + 1);
    let text = "value.map_or_else(|| 3, |v| v)";
    // value.map_or_else(|| 3, |v| v)
    let _ = text;
    (a, b)
}
