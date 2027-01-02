//! The control flow of a Java file is lowered once, and each of the null, qualifier and conversion
//! analyses solves it once, however many rules read them.

#[path = "common/fixtures.rs"]
mod fixtures;

use fixtures::{assert_typed, facts_of, fixture};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult, LanguageFrontend};
use ward_analysis_engine::application::rule::{CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::check::{FlowView, RuleCheck, UnitViews};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::application::checks::JvmCheckProvider;
use ward_lang_jvm::domain::checks::casts::impossible_conversion::{ImpossibleConversionCheck, Mode};
use ward_lang_jvm::domain::checks::nullness::null_flow::{self, NullDataflowCheck};
use ward_lang_jvm::domain::checks::nullness::qualifier_flow::{self, TypeQualifierCheck};
use ward_lang_jvm::domain::flow::JavaControlFlow;

/// Lowers as Java does and counts the calls, or gives no graph at all.
struct Counting {
    calls: AtomicUsize,
    graphs: bool,
}

impl ControlFlowLowering for Counting {
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let mut result = JavaControlFlow.lower(unit, tree);
        if !self.graphs {
            result.graphs.clear();
        }
        result
    }
}

const NULL_MODES: [&str; 16] = [
    "always-null",
    "always-null-exception",
    "closing-null",
    "argument-might-be-null",
    "nonnull-param-violation",
    "null-param-deref",
    "null-param-deref-nonvirtual",
    "null-param-deref-all-targets-dangerous",
    "store-into-nonnull-field",
    "nonnull-return-violation",
    "null-on-some-path",
    "null-on-some-path-exception",
    "guaranteed-deref",
    "guaranteed-deref-on-exception-path",
    "would-have-been-npe",
    "null-on-some-path-might-be-infeasible",
];

/// How often the flow of one file is lowered for all null rules, and the findings they give.
fn null_rules(graphs: bool) -> (usize, usize) {
    let flow = Arc::new(Counting { calls: AtomicUsize::new(0), graphs });
    let support = FrontendSupport::new(AnalysisLanguage::Java, Arc::new(JavaFrontend)).with_flow(flow.clone());
    let rules: Vec<RuleDefinition> = NULL_MODES
        .iter()
        .map(|mode| {
            let body = format!("check = \"null-dataflow\"\nmode = \"{mode}\"\nmessage = \"null\"\n");
            RuleDefinition::new(&format!("ward:java/{mode}"), [AnalysisLanguage::Java], RuleCapability::Types, AnalysisSeverity::Error, body).expect("rule")
        })
        .collect();
    let registry = CheckRegistry::new(vec![Box::new(JvmCheckProvider)]).expect("registry");
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    let source = fixture("np-always-null", "violating.java").expect("fixture");
    let result = engine.run(&[SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit")], &[support], &rules);
    assert!(result.execution_errors().is_empty() && result.not_run().is_empty());
    (flow.calls.load(Ordering::SeqCst), result.findings().len())
}

#[test]
fn the_flow_of_a_file_is_lowered_once_for_all_the_rules_that_read_it() {
    let (lowered, found) = null_rules(true);
    assert_eq!(lowered, 1);
    assert!(found > 0);
    // A check that lowered the file on its own would still find what the shared graphs do not hold.
    assert_eq!(null_rules(false), (1, 0));
}

/// The findings of `last` on the violating fixture of `rule` after `first` ran on the same views,
/// once the graphs of the views are taken away: `last` has them only when it solves nothing itself.
fn found_without_graphs(rule: &str, first: &dyn RuleCheck, last: &dyn RuleCheck) -> usize {
    let source = fixture(rule, "violating.java").expect("violating fixture");
    let facts = facts_of(rule, &source);
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let graphs = JavaControlFlow.lower(&unit, &tree).graphs;
    let mut views = UnitViews { flow: Some(FlowView { graphs, ..FlowView::default() }), ..UnitViews::default() };
    let alone = last.matches_typed(&tree, &unit, &facts).len();
    assert!(alone > 0, "{rule} reports its violating fixture");
    first.matches_typed_viewed(&tree, &unit, &facts, &views);
    views.flow = Some(FlowView::default());
    let shared = last.matches_typed_viewed(&tree, &unit, &facts, &views).len();
    assert_eq!(shared, alone, "{rule} reads what the first rule solved");
    let empty = UnitViews { flow: Some(FlowView::default()), ..UnitViews::default() };
    last.matches_typed_viewed(&tree, &unit, &facts, &empty).len()
}

/// Asserts that `check` without views, which lowers the file itself, reports the fixture of `rule`.
fn assert_alone(rule: &str, check: &dyn RuleCheck) {
    let source = fixture(rule, "violating.java").expect("violating fixture");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    assert_typed(rule, |tree, facts| check.matches_typed(tree, &unit, facts).iter().filter_map(|hit| hit.span).collect());
}

#[test]
fn the_null_flow_of_a_file_is_solved_once_for_all_patterns() {
    let check = |mode: &str| NullDataflowCheck::new(null_flow::Pattern::named(mode).expect("mode"), "null".to_owned());
    assert_eq!(found_without_graphs("np-always-null", &check("would-have-been-npe"), &check("always-null")), 0);
    assert_eq!(found_without_graphs("np-guaranteed-deref", &check("always-null"), &check("guaranteed-deref")), 0);
}

#[test]
fn the_qualifier_flow_of_a_file_is_solved_once_for_all_patterns() {
    let check = |mode: &str| TypeQualifierCheck::new(qualifier_flow::Pattern::named(mode).expect("mode"), "qualifier".to_owned());
    let (first, last) = (check("maybe-source-value-reaches-always-sink"), check("always-value-used-where-never-required"));
    assert_alone("tq-always-value-used-where-never-required", &last);
    assert_eq!(found_without_graphs("tq-always-value-used-where-never-required", &first, &last), 0);
}

#[test]
fn the_types_that_the_variables_of_a_file_hold_are_solved_once_for_all_conversions() {
    let check = |mode| ImpossibleConversionCheck::new(mode, "conversion".to_owned());
    assert_alone("bc-impossible-cast", &check(Mode::Cast));
    assert_eq!(found_without_graphs("bc-impossible-cast", &check(Mode::Instanceof), &check(Mode::Cast)), 0);
    assert_eq!(found_without_graphs("bc-impossible-instanceof", &check(Mode::Cast), &check(Mode::Instanceof)), 0);
}
