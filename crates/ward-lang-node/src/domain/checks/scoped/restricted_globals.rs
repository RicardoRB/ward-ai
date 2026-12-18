//! The check of globals a project forbids, with a message and a set of paths for each.

use super::support::{ViewedCheck, fill};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::ScopeView;
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

/// One forbidden global: where it is forbidden and what to tell the developer.
#[derive(Debug, Clone)]
pub struct RestrictedGlobal {
    name: String,
    message: Option<String>,
    paths: Vec<JavaRegex>,
    exclude_paths: Vec<JavaRegex>,
}

impl RestrictedGlobal {
    /// A global forbidden in the files `paths` match (every file when empty) except those
    /// `exclude_paths` match.
    #[must_use]
    pub const fn new(name: String, message: Option<String>, paths: Vec<JavaRegex>, exclude_paths: Vec<JavaRegex>) -> Self {
        Self { name, message, paths, exclude_paths }
    }

    fn applies_to(&self, path: &str) -> bool {
        let path = path.replace('\\', "/");
        let path = path.trim_start_matches("./");
        (self.paths.is_empty() || self.paths.iter().any(|glob| glob.is_whole_match(path)))
            && !self.exclude_paths.iter().any(|glob| glob.is_whole_match(path))
    }
}

/// Reports a read or write of a listed global: a name no declaration of the file resolves, so a
/// parameter, a local, an import or a `declare` of the same name is another binding and is left
/// alone, as is a property named like the global.
#[derive(Debug, Clone)]
pub struct RestrictedGlobalsCheck {
    globals: Vec<RestrictedGlobal>,
    message: String,
}

impl RestrictedGlobalsCheck {
    /// The check.
    #[must_use]
    pub const fn new(globals: Vec<RestrictedGlobal>, message: String) -> Self {
        Self { globals, message }
    }
}

impl ViewedCheck for RestrictedGlobalsCheck {
    fn scoped(&self, _root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let active: Vec<&RestrictedGlobal> = self.globals.iter().filter(|global| global.applies_to(unit.path())).collect();
        if active.is_empty() {
            return Vec::new();
        }
        view.scopes()
            .unresolved()
            .into_iter()
            .filter_map(|reference| {
                let global = active.iter().find(|global| global.name == reference.name)?;
                let message = global.message.clone().unwrap_or_else(|| fill(&self.message, &global.name));
                Some(RuleMatch::at(reference.span, message))
            })
            .collect()
    }
}
