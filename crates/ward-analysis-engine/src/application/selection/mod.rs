//! Reads `ward-rules.toml` and chooses the rules a run executes.
mod config_file;
mod global_exclude;
mod problems;
mod resolver;
mod selector;

pub use config_file::{DEFAULT_NAME, RuleConfigFile, RuleTable, Select};
pub use global_exclude::GlobalExcludes;

use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleDefinition;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use std::collections::BTreeSet;
use std::sync::LazyLock;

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

static BUNDLED_CONFLICTS: LazyLock<Vec<RuleConflict>> =
    LazyLock::new(|| parse_conflicts(include_str!("../../../resources/rule-conflicts.txt")).unwrap_or_default());

/// The contradicting pairs of the bundled rules, from `resources/rule-conflicts.txt`.
#[must_use]
pub fn bundled_conflicts() -> &'static [RuleConflict] {
    &BUNDLED_CONFLICTS
}

/// The pairs of `text`: one `first | second | reason` per line; blank lines and `#` comments are
/// skipped.
///
/// # Errors
/// Names the first line without three fields, which only a broken bundled file can have.
pub fn parse_conflicts(text: &str) -> Result<Vec<RuleConflict>, String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| match line.split(" | ").collect::<Vec<_>>()[..] {
            [first, second, reason] => Ok(RuleConflict::new(first, second, reason)),
            _ => Err(format!("rule-conflicts.txt: expected 'first | second | reason', got '{line}'")),
        })
        .collect()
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
    global_excludes: GlobalExcludes,
    target_versions: Vec<(AnalysisLanguage, u32)>,
    problems: Vec<String>,
}

impl RuleSet {
    pub(crate) fn new(
        rules: Vec<RuleDefinition>,
        exclude_paths: Vec<(String, Vec<JavaRegex>)>,
        problems: Vec<String>,
    ) -> Self {
        Self {
            rules,
            exclude_paths,
            global_excludes: GlobalExcludes::none(),
            target_versions: Vec::new(),
            problems,
        }
    }

    pub(crate) fn with_global_excludes(mut self, excludes: GlobalExcludes) -> Self {
        self.global_excludes = excludes;
        self
    }

    pub(crate) fn with_target_versions(mut self, versions: &[(AnalysisLanguage, u32)]) -> Self {
        self.target_versions = versions.to_vec();
        self
    }

    /// The target version `ward-rules.toml` sets for `language`, which replaces the detected one.
    #[must_use]
    pub fn target_version(&self, language: AnalysisLanguage) -> Option<u32> {
        self.target_versions.iter().find(|(set, _)| *set == language).map(|(_, version)| *version)
    }

    /// The files of the top-level `[exclude] paths` list, which no rule analyses.
    #[must_use]
    pub const fn global_excludes(&self) -> &GlobalExcludes {
        &self.global_excludes
    }

    /// A set that runs `rules` unchanged.
    #[must_use]
    pub fn of(rules: Vec<RuleDefinition>) -> Self {
        Self::new(rules, Vec::new(), Vec::new())
    }

    /// Resolves `file` against `catalog`. The result
    /// has problems or rules, not both.
    #[must_use]
    pub fn resolve(
        file: &RuleConfigFile,
        catalog: &[RuleDefinition],
        conflicts: &[RuleConflict],
    ) -> Self {
        resolver::resolve(file, catalog, conflicts)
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
