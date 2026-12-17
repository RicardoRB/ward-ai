pub fn checked(offset: i64) -> Option<usize> {
    let literal = 7 as usize;
    let _ = literal;
    usize::try_from(offset).ok()
}

pub fn text() -> &'static str {
    // offset as usize
    "offset as usize"
}
