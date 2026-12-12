fn names(value: Option<u8>, items: &[u8]) -> u8 {
    match value {
        whole @ _ => whole.unwrap_or(0),
    }
}
fn bind(items: &[u8]) {
    let kept @ _ = items;
    let _ = kept;
}
