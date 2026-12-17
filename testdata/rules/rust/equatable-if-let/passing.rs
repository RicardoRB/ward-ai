fn check(value: Option<u32>, plain: u32) -> bool {
    if value == Some(1) {
        return true;
    }
    if let Some(n) = value {
        return n == plain;
    }
    let note = "if let Some(1) = value";
    // if let Some(1) = value
    note.is_empty()
}
