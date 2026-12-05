//! The lexical scopes of a Kotlin file. Receivers and inherited members are not visible to the
//! analysis, so extension functions, receiver lambdas and classes with supertypes are open.

mod bodies;
mod expressions;
mod types;
mod walk;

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

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;
    use ward_analysis_api::domain::scope::{BindingKind, ReferenceAccess, ScopeKind};
    use ward_frontend::infrastructure::kotlin::KotlinFrontend;

    fn scopes_of(text: &str) -> Arc<UnitScopes> {
        let tree = KotlinFrontend::shape_text(text).expect("a valid file");
        let unit = SourceUnit::new("a.kt", AnalysisLanguage::Kotlin, text).expect("unit");
        let none = |_: &BTreeSet<String>| BTreeSet::new();
        KotlinScopes::new(Arc::new(none)).analyze(&unit, &tree)
    }

    #[test]
    fn a_parameter_and_a_local_live_in_their_function_and_block() {
        let scopes = scopes_of("fun f(a: Int) {\n    var b = a\n    b += 1\n}\n");
        let function = scopes
            .scopes()
            .iter()
            .find(|s| s.kind == ScopeKind::Function)
            .expect("function scope");
        assert_eq!(function.bindings[0].name, "a");
        assert_eq!(function.bindings[0].kind, BindingKind::Parameter);
        let local = scopes
            .bindings()
            .into_iter()
            .find(|b| b.name == "b")
            .expect("local b");
        assert_eq!(scopes.scopes()[local.scope].kind, ScopeKind::Block);
        let accesses: Vec<ReferenceAccess> =
            scopes.uses_of(local).iter().map(|r| r.access).collect();
        assert_eq!(
            accesses,
            [
                ReferenceAccess::Write,
                ReferenceAccess::Read,
                ReferenceAccess::Write
            ]
        );
    }

    #[test]
    fn a_lambda_without_parameters_declares_it_and_an_extension_is_open() {
        let scopes = scopes_of("fun String.g() = listOf(1).map { it + length }\n");
        let lambda = scopes
            .scopes()
            .iter()
            .find(|s| s.kind == ScopeKind::Lambda)
            .expect("lambda scope");
        assert!(lambda.open);
        assert_eq!(lambda.bindings[0].name, "it");
        let function = scopes
            .scopes()
            .iter()
            .find(|s| s.kind == ScopeKind::Function)
            .expect("function scope");
        assert!(function.open);
    }
}
