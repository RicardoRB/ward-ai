#[allow(unused_imports)]
use std::fmt;

#[allow(clippy::wildcard_imports)]
use std::io::*;

#[allow(dead_code)]
fn helper() {}

#[deprecated]
pub fn old() {}

pub fn text() -> &'static str {
    // #[allow(dead_code)] use std::fmt;
    "#[allow(dead_code)] use std::fmt;"
}
