//! The lexical scopes of a Java file: types, methods, blocks, lambdas and the names they bind.
//! A class with a supertype, an enum, an interface and an anonymous class are open scopes (they
//! inherit names this file does not spell), as is a file with a static wildcard import.

mod expressions;
mod walk;

use std::collections::BTreeSet;
use std::sync::Arc;
use walk::Walk;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, ScopeAnalysis};
use ward_analysis_api::domain::scope::{ClassScopes, ScopeBuilder, UnitScopes};

/// The scopes of Java files, over the builtin names of Java.
#[derive(Clone)]
pub struct JavaScopes {
    builtins: Arc<dyn BuiltinNames>,
}

impl JavaScopes {
    /// The analysis over `builtins`.
    #[must_use]
    pub fn new(builtins: Arc<dyn BuiltinNames>) -> Self {
        Self { builtins }
    }
}

impl ScopeAnalysis for JavaScopes {
    fn analyze(&self, _unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
        let mut walk = Walk::new(ScopeBuilder::new(tree.span, ClassScopes::Visible));
        walk.visit(tree);
        Arc::new(walk.finish())
    }

    fn builtins(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
        self.builtins.of(environments)
    }
}
