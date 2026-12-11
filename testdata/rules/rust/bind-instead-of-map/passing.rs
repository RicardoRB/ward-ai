fn double(value: Option<u32>, parsed: Result<u32, String>) {
    let a = value.map(|v| v * 2);
    let b = parsed.and_then(|v| if v > 1 { Ok(v) } else { Err(String::new()) });
    let c = value.and_then(|v| v.checked_mul(2));
    let text = "value.and_then(|v| Some(v * 2))";
    // value.and_then(|v| Some(v * 2))
    let _ = (a, b, c, text);
}
