fn read(values: &[u8]) -> u8 {
    // SAFETY: the slice has an element
    let first = values[0];
    first
}
// SAFETY: nothing here is unsafe
fn plain() -> u8 {
    1
}
