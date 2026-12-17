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
use walk::Walk;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, ProjectContext, ScopeAnalysis};
use ward_analysis_api::domain::scope::{ClassScopes, ScopeBuilder, UnitScopes};

/// The scopes of Python files, over the builtin names of Python.
#[derive(Clone)]
pub struct PythonScopes {
    builtins: Arc<dyn BuiltinNames>,
    classes: Arc<project::ProjectClasses>,
}

impl PythonScopes {
    /// The analysis over `builtins`.
    #[must_use]
    pub fn new(builtins: Arc<dyn BuiltinNames>) -> Self {
        Self {
            builtins,
            classes: Arc::default(),
        }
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
        Some(Arc::new(Self {
            builtins: Arc::clone(&self.builtins),
            classes: Arc::new(project::exceptions(project)),
        }))
    }

    fn project_digest(&self) -> String {
        project::digest(&self.classes)
    }

    fn project_class_bases(&self) -> BTreeMap<String, Vec<String>> {
        (*self.classes).clone()
    }
}
