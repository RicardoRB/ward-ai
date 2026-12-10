//! The lexical scopes of a Kotlin file. Receivers and inherited members are not visible to the
//! analysis, so extension functions, receiver lambdas and classes with supertypes are open.

mod bodies;
mod expressions;
mod types;
mod walk;

pub(crate) use expressions::plain_name;

use std::collections::BTreeSet;
use std::sync::Arc;
use walk::Walk;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, ScopeAnalysis};
use ward_analysis_api::domain::scope::{ClassScopes, ScopeBuilder, UnitScopes};

/// The scopes of Kotlin files, over the names the Kotlin standard library imports by default.
#[derive(Clone)]
pub struct KotlinScopes {
    builtins: Arc<dyn BuiltinNames>,
}

impl KotlinScopes {
    /// The analysis over `builtins`.
    #[must_use]
    pub fn new(builtins: Arc<dyn BuiltinNames>) -> Self {
        Self { builtins }
    }
}

impl ScopeAnalysis for KotlinScopes {
    fn analyze(&self, _unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
        let mut walk = Walk::new(ScopeBuilder::new(tree.span, ClassScopes::Visible));
        walk.visit(tree);
        Arc::new(walk.finish())
    }

    fn builtins(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
        self.builtins.of(environments)
    }
}
