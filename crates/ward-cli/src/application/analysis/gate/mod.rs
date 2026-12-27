//! The `ward` gate: chooses the rules of the check, runs them over the project's source units and
//! reports the findings.
//!
//! - `mod.rs`: [`AnalysisGate`] and its `execute`, which joins the steps below.
//! - `selection.rs`: the rules a check runs and the problems of choosing them.
//! - `architecture.rs`: the architecture rules built from the check's tables and the architecture file.
//! - `skipped.rs`: the files left out before analysis (minified, vendored, excluded, too large, too complex).
//! - `run.rs`: the type facts, project files and engine passes that produce the findings.
//! - `scope.rs`: which findings are reported (`--scope`, exclude paths, focus, suppressions).

mod architecture;
mod run;
mod scope;
mod selection;
mod skipped;

pub use selection::listed_with_file;

use super::ports::{ArchitectureFile, LanguageTypeFacts, ProjectManifests, RuleConfigurationFiles, RuleToolkit, SourceFiles, SourceUnits};
use super::results;
use crate::domain::config::AnalysisSettings;
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::oversize;
use crate::domain::project::Project;
use std::rc::Rc;
use ward_analysis_engine::application::selection::RuleSet;
use ward_analysis_engine::domain::rule::{ProjectFiles, RuleCapability, RuleDefinition};

/// The findings of the `ward` rules of one check; with `focus` only those in the edited files.
pub struct AnalysisGate {
    name: String,
    settings: AnalysisSettings,
    focus: Vec<String>,
    toolkit: Rc<RuleToolkit>,
    sources: Rc<dyn SourceUnits>,
    configurations: Rc<dyn RuleConfigurationFiles>,
    openapi: bool,
    manifests: Option<Rc<dyn ProjectManifests>>,
}

impl AnalysisGate {
    pub fn new(
        name: &str,
        settings: AnalysisSettings,
        focus: &[String],
        toolkit: Rc<RuleToolkit>,
        files: (Rc<dyn SourceUnits>, Rc<dyn RuleConfigurationFiles>),
    ) -> AnalysisGate {
        AnalysisGate { name: name.to_owned(), settings, focus: focus.to_vec(), toolkit, sources: files.0, configurations: files.1, openapi: false, manifests: None }
    }

    /// Runs only the OpenAPI rules the rule file chooses, as `openapi-lint` does; by default the
    /// OpenAPI rules are left out, since they read one specification, not the source files.
    pub fn only_openapi(mut self) -> AnalysisGate {
        self.openapi = true;
        self
    }

    /// The same gate handing the project checks the manifest files `manifests` reads, such as
    /// `package.json`.
    pub fn with_manifests(mut self, manifests: Rc<dyn ProjectManifests>) -> AnalysisGate {
        self.manifests = Some(manifests);
        self
    }
}

impl QualityGate for AnalysisGate {
    fn name(&self) -> &str {
        &self.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        if !self.toolkit.catalog_errors.is_empty() {
            return results::configuration_error(&self.name, &self.toolkit.catalog_errors);
        }
        if !self.settings.unsupported.is_empty() {
            return unavailable(&self.name, &self.settings.unsupported);
        }
        let (architecture, chosen) = self.toolkit.engine.phase("config", || {
            let architecture = self.configurations.architecture(&project.root, self.settings.architecture_file.as_deref()).unwrap_or_default();
            let chosen = self.rule_set(&project.root);
            (architecture, chosen)
        });
        let set = match chosen {
            Ok(set) if architecture.problems.is_empty() => set,
            chosen => {
                let problems: Vec<String> = chosen.err().unwrap_or_default().into_iter().chain(architecture.problems).collect();
                return results::configuration_error(&self.name, &problems);
            }
        };
        let rules: Vec<RuleDefinition> = set.rules().iter().filter(|rule| rule.capability() != RuleCapability::Text && self.runs(rule)).cloned().collect();
        log::debug!("event=ward-gate rules={}", rules.len());
        let typed = match self.toolkit.engine.phase("type facts", || self.type_facts(&project.root, &rules)) {
            Ok(typed) => typed,
            Err(problem) => return results::configuration_error(&self.name, &[problem]),
        };
        let files = self.toolkit.engine.phase("discovery", || {
            let read = self.sources.read_files(&project.root, &self.toolkit.languages());
            read.and_then(|found| self.project_files(&project.root).map(|manifests| (found, manifests)))
        });
        match files {
            Ok((found, manifests)) => self.check_files(project, found, &manifests, (&set, &rules, &architecture, &typed)),
            Err(error) => GateResult { summary: Some(error.0.clone()), stderr: error.0, ..GateResult::new(&self.name, GateStatus::ExecutionError) },
        }
    }
}

impl AnalysisGate {
    /// Leaves out the files that are not analysed, runs the rules over the rest and builds the result.
    fn check_files(&self, project: &Project, found: SourceFiles, manifests: &ProjectFiles, chosen: (&RuleSet, &[RuleDefinition], &ArchitectureFile, &[LanguageTypeFacts])) -> GateResult {
        let (set, rules, architecture, typed) = chosen;
        let (units, skipped, unanalysed) = self.toolkit.engine.phase("file filters", || {
            let (units, mut skipped) = self.without_skipped(found.units, set);
            let (units, oversized, unanalysed) = self.without_oversized(units, found.too_large);
            skipped.extend(oversized);
            let cache = self.toolkit.caches.open(&project.root, &self.settings.cache);
            let (units, complex, too_complex) = self.without_complex(units, oversize::SYNTAX_BUDGET, cache.as_ref());
            skipped.extend(complex);
            (units, skipped, unanalysed.into_iter().chain(too_complex).collect::<Vec<_>>())
        });
        let (run, counts, waiting) = self.analyse(&project.root, (&units, manifests), rules, set, (architecture, typed));
        let (run, suppressed) = self.honoring(results::with_errors(run, unanalysed), &units);
        let result = results::with_fail_on(results::result(&self.name, &run, rules), self.settings.fail_on);
        let result = results::with_suppressed(result, &suppressed);
        results::with_waiting(results::with_files(result, counts, skipped), waiting)
    }
}

/// A check that sets a key the Rust build cannot honour must not run without it.
fn unavailable(name: &str, keys: &[String]) -> GateResult {
    let message = format!("Gate '{name}' (ward) sets {} which the Rust build does not support yet; the 0.12.x jar runs it.", keys.join(", "));
    GateResult { stderr: message.clone(), summary: Some(message), ..GateResult::new(name, GateStatus::Unavailable) }
}

#[cfg(test)]
mod tests;
