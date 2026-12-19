//! Which rules a check runs: its own list, or the rule file that selects and tunes them.
use super::AnalysisGate;
use ward_analysis_engine::application::selection::{bundled_conflicts, RuleSet};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::rule::RuleDefinition;
use std::path::Path;

impl AnalysisGate {
    /// The rules of the check: the file selects and tunes them, else the check's own list, else all.
    pub(super) fn rule_set(&self, root: &Path) -> Result<RuleSet, Vec<String>> {
        let catalog = &self.toolkit.catalog;
        let set = match self.configurations.read(root, self.settings.rules_file.as_deref()) {
            Some(file) if !self.settings.rules.is_empty() => return Err(vec![listed_with_file(&self.name, file.name())]),
            Some(file) => RuleSet::resolve(&file, catalog, bundled_conflicts()),
            None => RuleSet::of(self.listed(catalog)?),
        };
        if set.problems().is_empty() { Ok(set) } else { Err(set.problems().to_vec()) }
    }

    pub(super) fn runs(&self, rule: &RuleDefinition) -> bool {
        rule.languages().contains(&AnalysisLanguage::OpenApi) == self.openapi
    }

    pub(super) fn listed(&self, catalog: &[RuleDefinition]) -> Result<Vec<RuleDefinition>, Vec<String>> {
        if self.settings.rules.is_empty() {
            return Ok(catalog.to_vec());
        }
        self.settings
            .rules
            .iter()
            .map(|id| catalog.iter().find(|rule| rule.id() == id).cloned().ok_or_else(|| vec![unknown(&self.name, id, catalog)]))
            .collect()
    }
}

/// The problem of a check that lists rules in ward.toml while its rule file exists.
pub fn listed_with_file(check: &str, file: &str) -> String {
    format!("ward.toml: [checks.{check}] rules: the list is set in ward.toml and {file} exists; remove it and select rules in {file} under [select]")
}

pub(super) fn unknown(check: &str, id: &str, catalog: &[RuleDefinition]) -> String {
    let known = if catalog.is_empty() {
        "No analysis rules are installed.".to_owned()
    } else {
        format!("Known rules: [{}].", catalog.iter().map(RuleDefinition::id).collect::<Vec<_>>().join(", "))
    };
    format!("Rule id '{id}' of check '{check}' is not a known analysis rule. {known}")
}
