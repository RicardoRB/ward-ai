fn large(value: Option<u32>) -> bool {
    value.map(|v| v > 3).unwrap_or_default()
}
fn both(value: Option<u32>) -> bool {
    value.map(|v| v > 3 && v < 9).unwrap_or_default()
}
