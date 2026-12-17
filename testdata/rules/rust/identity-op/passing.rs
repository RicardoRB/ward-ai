pub fn next(x: u32) -> u32 {
    x + 1
}

#[allow(clippy::identity_op)]
pub fn allowed(x: u32) -> u32 {
    x + 0
}

// x + 0
pub const WARD_1032_IN_A_STRING: &str = r##"x + 0"##;
