//! The checks that read the scopes of a unit: `undefined-name` and `unused-binding`.
use super::common::{FixedFrontend, branch, leaf, span, unit};
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage::Python;
use ward_analysis_api::domain::ir::{AnalysisSeverity, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ScopeAnalysis};
use ward_analysis_api::domain::scope::{
    BindingKind, ClassScopes, ReferenceAccess, ScopeBuilder, ScopeKind, UnitScopes,
};
use ward_analysis_engine::application::rule::{
    CheckRegistry, CoreCheckProvider, DeclarativeRuleMatcher, FrontendSupport, RuleEngine,
};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};

/// Scopes written by hand: `tmp` is assigned and never read, `kept` is read, `print` and
/// `missing` are read and declared nowhere, and `late` is read inside an open scope.
struct HandMade;

impl ScopeAnalysis for HandMade {
    fn analyze(&self, _unit: &SourceUnit, _tree: &SyntaxNode) -> Arc<UnitScopes> {
        let mut builder = ScopeBuilder::new(span(1, 1, 40), ClassScopes::Visible);
        builder.open(ScopeKind::Function, span(2, 1, 30));
        let flags = BTreeSet::new;
        builder.declare("tmp", BindingKind::Variable, span(3, 1, 3), flags());
        builder.declare("kept", BindingKind::Variable, span(4, 1, 4), flags());
        builder.declare("_skip", BindingKind::Variable, span(5, 1, 5), flags());
        builder.reference("tmp", span(3, 1, 3), ReferenceAccess::Write);
        builder.reference("kept", span(6, 1, 4), ReferenceAccess::Read);
        builder.reference("print", span(7, 1, 5), ReferenceAccess::Read);
        builder.reference("missing", span(8, 1, 7), ReferenceAccess::Read);
        let open = builder.open(ScopeKind::Function, span(9, 1, 20));
        builder.mark_open(open);
        builder.reference("late", span(10, 1, 4), ReferenceAccess::Read);
        Arc::new(builder.build())
    }

    fn builtins(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
        environments
            .contains("python")
            .then(|| "print".to_owned())
            .into_iter()
            .collect()
    }
}

fn reported(body: &str, scoped: bool) -> Vec<String> {
    let registry = CheckRegistry::new(vec![Box::new(CoreCheckProvider)]).expect("registry");
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    let tree = branch("file", vec![leaf("NAME", "x", 1, 1)]);
    let frontend = Arc::new(FixedFrontend::default().with("a.py", tree, vec![]));
    let mut support =
        FrontendSupport::new(Python, Arc::clone(&frontend) as Arc<dyn LanguageFrontend>);
    if scoped {
        support = support.with_scopes(Arc::new(HandMade));
    }
    let rule = RuleDefinition::new(
        "ward:python/x",
        [Python],
        RuleCapability::Scopes,
        AnalysisSeverity::Warning,
        body,
    )
    .expect("rule");
    let result = engine.run(&[unit("a.py", Python, "x\n")], &[support], &[rule]);
    result
        .findings()
        .iter()
        .map(|finding| format!("{}:{}", finding.line().unwrap_or(0), finding.message()))
        .collect()
}

#[test]
fn an_unused_binding_is_reported_once_and_an_underscore_name_is_not() {
    let found = reported("check = \"unused-binding\"\nmessage = \"{value} unused\"", true);
    assert_eq!(found, vec!["3:tmp unused"]);
}

#[test]
fn an_undefined_name_is_reported_unless_a_builtin_or_an_open_scope_supplies_it() {
    let body = "check = \"undefined-name\"\nmessage = \"{value} undefined\"";
    assert_eq!(reported(body, true), vec!["7:print undefined", "8:missing undefined"]);
    let with_builtins = format!("{body}\nenvironments = [\"python\"]");
    assert_eq!(reported(&with_builtins, true), vec!["8:missing undefined"]);
}

#[test]
fn a_frontend_without_scopes_reports_nothing_and_the_rule_is_not_run() {
    let body = "check = \"undefined-name\"\nmessage = \"{value} undefined\"";
    assert!(reported(body, false).is_empty());
}
