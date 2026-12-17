fn double(value: Option<u32>, parsed: Result<u32, String>) {
    let a = value.and_then(|v| Some(v * 2));
    let b = parsed.and_then(|v| Ok(v + 1));
    let _ = (a, b);
}
