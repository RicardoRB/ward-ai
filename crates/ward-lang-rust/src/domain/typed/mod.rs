//! The checks whose decision rests on a type, which Rust has no resolver for: they read the type
//! that the source states and report nothing where the file does not state it.
mod checks;
mod locals;
mod names;
mod returns;

pub use checks::{
    ForKvMapCheck, GetFirstCheck, IterKvMapCheck, LenZeroCheck, ManualContainsCheck, MapCloneCheck, RedundantClosureCheck,
};

use ward_analysis_engine::domain::regex::StdBuiltin;

/// A pattern written with Java's ASCII `\w`, which the `regex` crate reads as Unicode.
pub(crate) fn ascii(pattern: &str) -> StdBuiltin {
    StdBuiltin::new(&pattern.replace(r"\w", "[0-9A-Za-z_]"))
}
