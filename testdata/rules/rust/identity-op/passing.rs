pub fn next(x: u32) -> u32 {
    x + 1
}

#[allow(clippy::identity_op)]
pub fn allowed(x: u32) -> u32 {
    x + 0
}
