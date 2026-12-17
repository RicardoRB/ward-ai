//! The flow lowering reads the scopes the scope rules built.
use ward_lang_rust::domain::flow::RustControlFlow;
use ward_lang_rust::domain::scopes::scopes_of;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend, ScopeAnalysis};
use ward_analysis_api::domain::scope::UnitScopes;
use ward_frontend::infrastructure::rust::RustFrontend;

#[derive(Default)]
struct Counting(AtomicUsize);

impl ScopeAnalysis for Counting {
    fn analyze(&self, _unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Arc::new(scopes_of(tree))
    }

    fn builtins(&self, _environments: &BTreeSet<String>) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

#[test]
fn a_shared_scope_analysis_gives_the_graphs_of_an_own_build() {
    let unit = SourceUnit::new("a.rs", AnalysisLanguage::Rust, "fn f(x: i32) -> i32 { let y = x; y }")
        .expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    let counting = Arc::new(Counting::default());
    let shared = RustControlFlow::sharing(counting.clone()).lower(&unit, &tree);
    let own = RustControlFlow::default().lower(&unit, &tree);
    assert_eq!(counting.0.load(Ordering::SeqCst), 1);
    assert_eq!(shared.graphs, own.graphs);
    assert_eq!(shared.graphs.len(), 1);
}
