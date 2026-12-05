//! Loads the bundled secret rules and their default allowlist.

mod cache;
mod files;
mod rules;

pub use cache::FileResultCache;
pub use files::{read_text, TextRead};
pub use rules::{bundled_allowlist, bundled_rules, parse_rules, RuleFileError};
