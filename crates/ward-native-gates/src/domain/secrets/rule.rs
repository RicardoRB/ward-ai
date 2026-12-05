//! A secret rule and the position of a match it reports.

use super::allowlist::Allowlist;
use crate::domain::gate::Severity;
use ward_analysis_engine::domain::regex::JavaRegex;

#[derive(Debug, Clone)]
pub struct SecretRule {
    pub id: String,
    pub regex: Option<JavaRegex>,
    pub path: Option<JavaRegex>,
    /// Lower-cased.
    pub keywords: Vec<String>,
    pub entropy: Option<f64>,
    pub secret_group: usize,
    pub multiline: bool,
    pub allowlists: Vec<Allowlist>,
    pub message: String,
    pub severity: Severity,
}

/// Where a match begins: 1-based line and column (in UTF-16 units, as Java counts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecretMatch {
    pub line: u32,
    pub column: u32,
}

/// The result of one rule on one file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleRun {
    pub matches: Vec<SecretMatch>,
    /// The regex engine gave up on the file, so the rule did not finish it.
    pub over_budget: bool,
}
