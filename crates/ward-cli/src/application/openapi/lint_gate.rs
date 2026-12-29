//! Lints the committed OpenAPI spec with the native `ward:openapi/*` rules: no executable, no tool
//! on the path. It loads the spec and the files its references name, refuses an inline
//! `x-lint-ignore`, and runs the rules through the analysis engine. A spec or reference that cannot
//! be used is an execution error, never a pass; an error or a warning fails the gate, a note does
//! not.

use super::ports::ProjectFiles;
use crate::domain::partial::Focus;
use crate::application::analysis::{AnalysisGate, RuleConfigurationFiles, RuleToolkit, SourceUnits};
use crate::domain::config::{AnalysisSettings, WardError};
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::project::Project;
use std::path::Path;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_lang_openapi::domain::document::{self, DocNode, LoadError, OpenApiDocument};

const INLINE_IGNORE: &str = "x-lint-ignore";

/// `openapi-lint`.
pub struct OpenApiLintGate {
    name: String,
    spec: String,
    rules_file: Option<String>,
    toolkit: Rc<RuleToolkit>,
    configurations: Rc<dyn RuleConfigurationFiles>,
    files: Rc<dyn ProjectFiles>,
}

/// The units of one run, already read.
struct FixedUnits(Vec<SourceUnit>);

impl SourceUnits for FixedUnits {
    fn read(&self, _: &Path, _: &[AnalysisLanguage]) -> Result<Vec<SourceUnit>, WardError> {
        Ok(self.0.clone())
    }
}

impl OpenApiLintGate {
    pub fn new(
        name: &str,
        spec: &str,
        rules_file: Option<&str>,
        toolkit: Rc<RuleToolkit>,
        configurations: Rc<dyn RuleConfigurationFiles>,
        files: Rc<dyn ProjectFiles>,
    ) -> OpenApiLintGate {
        OpenApiLintGate {
            name: name.to_owned(),
            spec: spec.to_owned(),
            rules_file: rules_file.map(str::to_owned),
            toolkit,
            configurations,
            files,
        }
    }

    fn stopped(&self, status: GateStatus, summary: String) -> GateResult {
        GateResult { summary: Some(summary), ..GateResult::new(&self.name, status) }
    }

    fn load_error(&self, errors: &[LoadError]) -> GateResult {
        log::info!("event=openapi-lint-load-error gate={} problems={}", self.name, errors.len());
        GateResult {
            summary: errors.first().map(LoadError::describe),
            stderr: errors.iter().map(LoadError::describe).collect::<Vec<_>>().join("\n"),
            ..GateResult::new(&self.name, GateStatus::ExecutionError)
        }
    }

    fn units(&self, root: &Path, document: &OpenApiDocument) -> Vec<SourceUnit> {
        document
            .files()
            .keys()
            .filter_map(|path| {
                let text = self.files.read(root, path)?;
                SourceUnit::new(path, AnalysisLanguage::OpenApi, &text).ok()
            })
            .collect()
    }

    fn lint(&self, project: &Project, document: &OpenApiDocument) -> GateResult {
        let units = self.units(&project.root, document);
        log::info!("event=openapi-lint-start gate={} files={}", self.name, units.len());
        let settings = AnalysisSettings { rules_file: self.rules_file.clone(), ..AnalysisSettings::default() };
        let files: (Rc<dyn SourceUnits>, Rc<dyn RuleConfigurationFiles>) = (Rc::new(FixedUnits(units)), Rc::clone(&self.configurations));
        let gate = AnalysisGate::new(&self.name, settings, &Focus::Project, Rc::clone(&self.toolkit), files).only_openapi();
        // One check, one line: the per-category lines are for the ward gate only.
        let mut result = gate.execute(project);
        result.sections = Vec::new();
        let policed = failing_on_warnings(result);
        log::info!("event=openapi-lint-done gate={} status={:?}", self.name, policed.status);
        policed
    }
}

/// The gate fails on error and warning findings, like `-n warn`; notes are reported.
fn failing_on_warnings(result: GateResult) -> GateResult {
    if result.status == GateStatus::Passed && result.warnings.is_some_and(|warnings| warnings > 0) {
        GateResult { status: GateStatus::Failed, ..result }
    } else {
        result
    }
}

/// The first loaded file that has the `x-lint-ignore` key as an object key.
fn inline_ignore(document: &OpenApiDocument) -> Option<String> {
    document.files().values().find_map(ignore_in)
}

fn ignore_in(root: &DocNode) -> Option<String> {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.get(INLINE_IGNORE).is_some() {
            return Some(node.file.clone());
        }
        stack.extend(node.children());
    }
    None
}

impl QualityGate for OpenApiLintGate {
    fn name(&self) -> &str {
        &self.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        let root = project.root.as_path();
        if !self.files.exists(root, &self.spec) {
            log::info!("event=openapi-lint-refused gate={} reason=no-spec", self.name);
            return self.stopped(GateStatus::Failed, format!("The OpenAPI spec {} does not exist.", self.spec));
        }
        let loaded = document::load(&self.spec, &|path| self.files.read(root, path));
        let Some(document) = loaded.document else {
            return self.load_error(&loaded.errors);
        };
        if let Some(file) = inline_ignore(&document) {
            log::info!("event=openapi-lint-refused gate={} reason=ignore", self.name);
            return self.stopped(GateStatus::Failed, format!("Inline lint ignores ({INLINE_IGNORE}) are not allowed in {file}."));
        }
        self.lint(project, &document)
    }
}
