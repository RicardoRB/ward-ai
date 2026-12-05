//! Compiles a fixed pattern once. A pattern that does not compile matches nothing: the patterns
//! are literals of this crate and the unit tests exercise every one.

use regex::Regex;
use std::sync::OnceLock;

pub fn compiled(cell: &'static OnceLock<Option<Regex>>, source: &str) -> Option<&'static Regex> {
    cell.get_or_init(|| Regex::new(source).ok()).as_ref()
}
