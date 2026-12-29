//! Loads the packaged rule files: each is read, each body is compiled once, and ids are unique.
use super::rule_file::RuleFile;
use crate::domain::rule::{RuleConfigurationError, RuleDefinition, RuleMatcher};
use std::collections::BTreeSet;

/// The name and text of one rule file.
#[derive(Debug, Clone)]
pub struct RuleSource {
    /// The resource name, which a problem names.
    pub name: String,
    /// The TOML text.
    pub text: String,
}

/// The rules of the files that could be used and one message for each that could not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleLoad {
    /// The rules, in file order.
    pub rules: Vec<RuleDefinition>,
    /// One message per file that is skipped as a whole.
    pub errors: Vec<String>,
}

/// Loads `files` in order. A file that cannot be used is skipped as a whole and reported.
#[must_use]
pub fn load_rules(files: &[RuleSource], matcher: &dyn RuleMatcher) -> RuleLoad {
    let mut load = RuleLoad::default();
    for source in files {
        match read_file(source, matcher, &load.rules) {
            Ok(rules) => load.rules.extend(rules),
            Err(error) => {
                log::debug!("event=rule-file-skipped file={}", source.name);
                load.errors.push(error.to_string());
            }
        }
    }
    log::debug!(
        "event=rules-loaded rules={} errors={}",
        load.rules.len(),
        load.errors.len()
    );
    load
}

fn read_file(
    source: &RuleSource,
    matcher: &dyn RuleMatcher,
    loaded: &[RuleDefinition],
) -> Result<Vec<RuleDefinition>, RuleConfigurationError> {
    let rules = RuleFile::read(&source.name, &source.text)?;
    for rule in &rules {
        check_body(matcher, &source.name, rule)?;
    }
    require_unique(loaded, &rules)?;
    Ok(rules)
}

/// Builds the rule once so that a body that cannot be used is reported with its file.
fn check_body(
    matcher: &dyn RuleMatcher,
    resource: &str,
    rule: &RuleDefinition,
) -> Result<(), RuleConfigurationError> {
    matcher.compile(rule).map(drop).map_err(|error| {
        RuleConfigurationError::new(format!(
            "Analysis rule file '{resource}' cannot be used: rule '{}' cannot be used: {error}. Its rules are skipped.",
            rule.id()
        ))
    })
}

/// Fails when two of the rules share an id.
///
/// # Errors
/// Fails, naming the id, when `file` repeats an id of `loaded` or of itself.
pub fn require_unique(
    loaded: &[RuleDefinition],
    file: &[RuleDefinition],
) -> Result<(), RuleConfigurationError> {
    let mut ids = BTreeSet::new();
    claim_ids(&mut ids, loaded)?;
    claim_ids(&mut ids, file)
}

/// Adds the ids of `file` to `ids`, or none of them when one is taken. A caller that loads many files keeps one `ids`, so
/// that each file costs its own rules and not all those loaded before it.
///
/// # Errors
/// Fails, naming the id, when `file` repeats an id of `ids` or of itself.
pub fn claim_ids(ids: &mut BTreeSet<String>, file: &[RuleDefinition]) -> Result<(), RuleConfigurationError> {
    let mut own = BTreeSet::new();
    if let Some(rule) = file.iter().find(|rule| ids.contains(rule.id()) || !own.insert(rule.id())) {
        return Err(RuleConfigurationError::new(format!(
            "Analysis rule id '{}' is defined more than once. Each rule needs its own id.",
            rule.id()
        )));
    }
    ids.extend(own.into_iter().map(str::to_owned));
    Ok(())
}
