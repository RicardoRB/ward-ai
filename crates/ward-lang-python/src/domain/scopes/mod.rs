//! The lexical scopes of a Python file. Names listed in a literal `__all__` are exported. A
//! `from m import *`, and a call of `exec`, `eval`, `locals` or `vars` make a scope open, because
//! they can bring in names that this file does not spell.

mod bindings;
mod definitions;
mod imports;
use crate::domain::flow::project;
mod statements;
mod walk;

use super::exports::declared_all;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use crate::domain::checks::modules_by_directory;
use walk::Walk;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, ProjectContext, ScopeAnalysis};
use ward_analysis_api::domain::scope::{ClassScopes, ScopeBuilder, UnitScopes};

/// The scopes of Python files, over the builtin names of Python.
#[derive(Clone)]
pub struct PythonScopes {
    builtins: Arc<dyn BuiltinNames>,
    /// How the facts of the files are kept between runs.
    entries: Option<Arc<dyn project::FactEntries>>,
    classes: Arc<project::ProjectClasses>,
    modules: Arc<BTreeMap<String, BTreeSet<String>>>,
}

impl PythonScopes {
    /// The analysis over `builtins`.
    #[must_use]
    pub fn new(builtins: Arc<dyn BuiltinNames>) -> Self {
        Self {
            builtins,
            entries: None,
            classes: Arc::default(),
            modules: Arc::default(),
        }
    }

    /// The same analysis, keeping the facts of the files in the cache of a run as `entries` says.
    /// Without it nothing is read from or written to the cache.
    #[must_use]
    pub fn with_fact_entries(mut self, entries: Arc<dyn project::FactEntries>) -> Self {
        self.entries = Some(entries);
        self
    }
}

impl ScopeAnalysis for PythonScopes {
    fn analyze(&self, _unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
        let builder = ScopeBuilder::new(tree.span, ClassScopes::Skipped);
        let exported: HashSet<String> =
            declared_all(tree).unwrap_or_default().into_iter().collect();
        let mut walk = Walk::new(builder, exported);
        walk.visit(tree);
        Arc::new(walk.finish())
    }

    fn builtins(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
        self.builtins.of(environments)
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn ScopeAnalysis>> {
        let mut files = project::ProjectFiles::load(project, self.entries.as_deref());
        let classes = files.exceptions();
        files.save("scopes");
        Some(Arc::new(Self {
            builtins: Arc::clone(&self.builtins),
            entries: self.entries.clone(),
            classes: Arc::new(classes),
            modules: Arc::new(modules_by_directory(project.units.iter().filter(|unit| unit.language() == AnalysisLanguage::Python).map(SourceUnit::path))),
        }))
    }

    fn project_digest(&self) -> String {
        let modules: Vec<String> = self.modules.iter().map(|(directory, names)| format!("{directory}:{}", names.iter().cloned().collect::<Vec<_>>().join(","))).collect();
        format!("{}\n{}", project::digest(&self.classes), modules.join(";"))
    }

    fn project_modules(&self) -> BTreeMap<String, BTreeSet<String>> {
        (*self.modules).clone()
    }

    fn project_class_bases(&self) -> BTreeMap<String, Vec<String>> {
        (*self.classes).clone()
    }
}
