fn large(value: Option<u32>) -> bool {
    let size = value.map(|v| v + 3).unwrap_or_default();
    let note = "value.map(|v| v > 3).unwrap_or_default()";
    // value.map(|v| v > 3).unwrap_or_default()
    let _ = (size, note);
    value.is_some_and(|v| v > 3)
}
