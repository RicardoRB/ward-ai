#![allow(dead_code)]
#[expect(dead_code)]
fn unused() {}

// #[allow(dead_code)]
pub const WARD_1032_IN_A_STRING: &str = r##"#[allow(dead_code)]"##;

#[allow(unknown_lints, clippy::manual_noop_waker)]
impl Wake for Noop {}
