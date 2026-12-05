//! Loads the bundled secret rules and their default allowlist.

mod cache;
mod files;
mod git_history;
mod patch_parser;
mod prompt;
mod rules;

pub use cache::FileResultCache;
pub use git_history::GitCliHistory;
pub use prompt::scan_prompt;
pub use files::{read_text, TextRead};
pub use rules::{bundled_allowlist, bundled_rules, parse_rules, RuleFileError};
