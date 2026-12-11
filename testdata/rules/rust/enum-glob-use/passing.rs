use std::collections::*;
use std::fmt;

pub enum Color {
    Red,
    Blue,
}

// use Color::*;
pub fn described() -> &'static str {
    "use Color::*;"
}
