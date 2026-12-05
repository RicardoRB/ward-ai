//! The options of a `duplicate-code` rule, read from its body: one `key = value` line each, and a
//! key the body leaves out keeps its default.

use std::collections::HashMap;

/// The copy length that PMD CPD and jscpd default to.
pub const DEFAULT_MIN_TOKENS: usize = 100;
/// The share limit that never trips.
pub const NO_SHARE_LIMIT: usize = 100;

const MIN_TOKENS: &str = "min-tokens";
const IGNORE_LITERALS: &str = "ignore-literals";
const IGNORE_IDENTIFIERS: &str = "ignore-identifiers";
const IGNORE_ANNOTATIONS: &str = "ignore-annotations";
const MAX_PERCENT: &str = "max-duplicated-percent";

/// What a duplicate-code rule compares and reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuplicateCodeOptions {
    /// The fewest tokens a copy must have to be reported.
    pub min_tokens: usize,
    /// Whether literals compare equal whatever their text.
    pub ignore_literals: bool,
    /// Whether identifiers compare equal whatever their name.
    pub ignore_identifiers: bool,
    /// Whether annotations are left out of the comparison.
    pub ignore_annotations: bool,
    /// The largest share of tokens, in percent, that copies may cover; 100 turns the limit off.
    pub max_duplicated_percent: usize,
}

impl DuplicateCodeOptions {
    /// Reads the options from a rule body.
    ///
    /// # Errors
    /// Fails when a number option is not a number, the minimum is below one or the share limit is
    /// above 100.
    pub fn parse(body: &str) -> Result<Self, String> {
        let values: HashMap<&str, &str> = body
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim(), value.trim()))
            .collect();
        let options = Self {
            min_tokens: number(&values, MIN_TOKENS, DEFAULT_MIN_TOKENS)?,
            ignore_literals: flag(&values, IGNORE_LITERALS),
            ignore_identifiers: flag(&values, IGNORE_IDENTIFIERS),
            ignore_annotations: flag(&values, IGNORE_ANNOTATIONS),
            max_duplicated_percent: number(&values, MAX_PERCENT, NO_SHARE_LIMIT)?,
        };
        if options.min_tokens < 1 {
            return Err("min-tokens must be at least 1".to_owned());
        }
        if options.max_duplicated_percent > NO_SHARE_LIMIT {
            return Err("max-duplicated-percent must be from 0 to 100".to_owned());
        }
        Ok(options)
    }
}

fn number(values: &HashMap<&str, &str>, key: &str, fallback: usize) -> Result<usize, String> {
    values.get(key).map_or(Ok(fallback), |text| {
        text.parse().map_err(|_| format!("{key} is not a number"))
    })
}

fn flag(values: &HashMap<&str, &str>, key: &str) -> bool {
    values.get(key).is_some_and(|text| *text == "true")
}
