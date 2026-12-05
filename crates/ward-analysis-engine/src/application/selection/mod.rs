//! Reads `ward-rules.toml` and chooses the rules a run executes.
mod config_file;
mod problems;
mod resolver;
mod selector;

pub use config_file::{DEFAULT_NAME, RuleConfigFile, RuleTable, Select};
pub use resolver::JAVA_RELEASE_OPTION;

use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleDefinition;
use std::collections::BTreeSet;

/// Two rules that contradict each other: no code can pass both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleConflict {
    /// The first rule id.
    pub first: String,
    /// The second rule id.
    pub second: String,
    /// Why no code passes both.
    pub reason: String,
}

impl RuleConflict {
    /// A pair of ids and the reason.
    #[must_use]
    pub fn new(first: &str, second: &str, reason: &str) -> Self {
        Self {
            first: first.to_owned(),
            second: second.to_owned(),
            reason: reason.to_owned(),
        }
    }
}

/// The ids a `[select]` table picks and the problems found while picking them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    ids: BTreeSet<String>,
    problems: Vec<String>,
}

impl Selection {
    /// The ids of the selected rules.
    #[must_use]
    pub const fn ids(&self) -> &BTreeSet<String> {
        &self.ids
    }

    /// The problems, each naming the file, table and key.
    #[must_use]
    pub fn problems(&self) -> &[String] {
        &self.problems
    }
}

/// Applies `select` to `catalog`.
#[must_use]
pub fn select(
    select: &Select,
    catalog: &[RuleDefinition],
    conflicts: &[RuleConflict],
) -> Selection {
    let mut problems = problems::Problems::new(&select.file, &[]);
    let chosen = selector::selected(select, catalog, conflicts, &mut problems);
    Selection {
        ids: chosen.iter().map(|rule| rule.id().to_owned()).collect(),
        problems: problems.messages().to_vec(),
    }
}

/// The rules one run executes after configuration.
#[derive(Debug, Clone)]
pub struct RuleSet {
    rules: Vec<RuleDefinition>,
    exclude_paths: Vec<(String, Vec<JavaRegex>)>,
    problems: Vec<String>,
}

impl RuleSet {
    pub(crate) const fn new(
        rules: Vec<RuleDefinition>,
        exclude_paths: Vec<(String, Vec<JavaRegex>)>,
        problems: Vec<String>,
    ) -> Self {
        Self {
            rules,
            exclude_paths,
            problems,
        }
    }

    /// A set that runs `rules` unchanged.
    #[must_use]
    pub const fn of(rules: Vec<RuleDefinition>) -> Self {
        Self::new(rules, Vec::new(), Vec::new())
    }

    /// Resolves `file` against `catalog` for a project on `java_release` (0 when unknown). The result
    /// has problems or rules, not both.
    #[must_use]
    pub fn resolve(
        file: &RuleConfigFile,
        catalog: &[RuleDefinition],
        java_release: u32,
        conflicts: &[RuleConflict],
    ) -> Self {
        resolver::resolve(file, catalog, java_release, conflicts)
    }

    /// The rules with options and severity applied.
    #[must_use]
    pub fn rules(&self) -> &[RuleDefinition] {
        &self.rules
    }

    /// By rule id, the patterns of the paths that rule leaves out.
    #[must_use]
    pub fn exclude_paths(&self) -> &[(String, Vec<JavaRegex>)] {
        &self.exclude_paths
    }

    /// The configuration problems; when there are any, no rule runs.
    #[must_use]
    pub fn problems(&self) -> &[String] {
        &self.problems
    }
}
