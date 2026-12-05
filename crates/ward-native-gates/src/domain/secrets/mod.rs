//! The `ward:secrets/*` text rules: a regex per rule, keyword and entropy filters, allowlists.

mod allowlist;
pub mod cache;
mod entropy;
mod glob;
pub mod prompt;
pub mod history;
mod regions;
mod rule;
mod scan;

pub use allowlist::{Allowlist, Target};
pub use rule::{RuleRun, SecretMatch, SecretRule};
pub use glob::exclude_glob;
pub use scan::OVER_BUDGET;

/// A text file to scan: root-relative path and content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFile {
    pub path: String,
    pub text: String,
}
