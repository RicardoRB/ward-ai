//! The checks whose decision rests on a type, which Rust has no resolver for: they read the type
//! that the source states and report nothing where the file does not state it.
mod checks;
mod locals;
mod names;
mod returns;

pub use checks::{ForKvMapCheck, GetFirstCheck, LenZeroCheck, MapCloneCheck, RedundantClosureCheck};

use regex::Regex;

/// A pattern written with Java's ASCII `\w`, which the `regex` crate reads as Unicode.
pub(crate) fn ascii(pattern: &str) -> Regex {
    Regex::new(&pattern.replace(r"\w", "[0-9A-Za-z_]")).expect("valid pattern")
}
