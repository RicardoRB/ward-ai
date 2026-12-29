use super::*;
use crate::application::rule::RuleEngine;
use crate::domain::rule::{CompiledRule, RuleCapability, RuleMatcher};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity, Span, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisFailed, LanguageFrontend, ParseResult, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

struct Parser;

impl LanguageFrontend for Parser {
    fn parse(&self, _: &SourceUnit) -> ParseResult {
        ParseResult { tree: SyntaxNode::leaf("x", Span::new(1, 1, 1, 2, 0, 1).expect("span")), diagnostics: Vec::new() }
    }
}

struct NoRules;

impl RuleMatcher for NoRules {
    fn compile(&self, _: &RuleDefinition) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        Err(AnalysisFailed::new("none"))
    }
}

/// Facts that give a load for any unit asked about, and count the asks and the ended loads.
#[derive(Default)]
struct Loads {
    asked: AtomicUsize,
    ended: Arc<AtomicBool>,
    fails: bool,
}

impl TypeFacts for Loads {
    fn facts_in(&self, _: &SourceUnit, _: Option<&SyntaxNode>, _: &[Span], _: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        Arc::new(UnitTypeFacts::default())
    }

    fn load_early(&self, units: &[&SourceUnit]) -> Option<Box<dyn FnOnce() + Send>> {
        self.asked.fetch_add(units.len(), Ordering::SeqCst);
        let (ended, fails) = (Arc::clone(&self.ended), self.fails);
        Some(Box::new(move || {
            std::thread::sleep(Duration::from_millis(50));
            assert!(!fails, "the load stops");
            ended.store(true, Ordering::SeqCst);
        }))
    }
}

fn rule(capability: RuleCapability) -> RuleDefinition {
    RuleDefinition::new("ward:java/typed", [AnalysisLanguage::Java], capability, AnalysisSeverity::Error, "fake").expect("rule")
}

/// An engine of `threads` threads, and the frontends of Java with `facts`.
fn engine(threads: usize, facts: &Arc<Loads>) -> (RuleEngine, Vec<FrontendSupport>) {
    let engine = RuleEngine::new(Arc::new(NoRules)).with_work_limit(Arc::new(WorkLimit::new(threads).expect("limit")));
    let facts: Arc<dyn TypeFacts> = facts.clone();
    (engine, vec![FrontendSupport::new(AnalysisLanguage::Java, Arc::new(Parser)).with_type_facts(facts)])
}

fn units() -> Vec<SourceUnit> {
    vec![SourceUnit::new("A.java", AnalysisLanguage::Java, "class A {}").expect("unit"), SourceUnit::new("b.py", AnalysisLanguage::Python, "x = 1").expect("unit")]
}

/// How many units the facts are asked about, and whether a load has ended when the work's result is
/// given, for a check of `edited` with a rule of `capability` on `threads` threads.
fn loaded(threads: usize, capability: RuleCapability, edited: &str) -> (usize, bool) {
    let facts = Arc::new(Loads::default());
    let (engine, frontends) = engine(threads, &facts);
    let edited: Vec<String> = std::iter::once(edited).filter(|path| !path.is_empty()).map(str::to_owned).collect();
    let given = engine.early_loads((&frontends, &[rule(capability)]), &units(), &edited).beside(|| 7);
    assert_eq!(given, 7);
    (facts.asked.load(Ordering::SeqCst), facts.ended.load(Ordering::SeqCst))
}

#[test]
fn a_load_starts_for_an_edited_file_a_rule_reads_types_of_and_ends_before_the_result() {
    assert_eq!(loaded(2, RuleCapability::Types, "A.java"), (1, true));
}

#[test]
fn no_load_starts_without_a_rule_that_reads_types_of_an_edited_unit_or_with_one_thread() {
    assert_eq!(loaded(2, RuleCapability::Syntax, "A.java"), (0, false), "no rule reads types");
    assert_eq!(loaded(2, RuleCapability::Types, "b.py"), (0, false), "another language");
    assert_eq!(loaded(2, RuleCapability::Types, "gone.java"), (0, false), "not a unit: excluded, generated or over the limit");
    assert_eq!(loaded(2, RuleCapability::Types, ""), (0, false), "no edited file is analysed alone");
    assert_eq!(loaded(1, RuleCapability::Types, "A.java"), (0, false), "one thread");
}

#[test]
fn a_load_that_panics_fails_the_run_after_the_work() {
    let facts = Arc::new(Loads { fails: true, ..Loads::default() });
    let (engine, frontends) = engine(2, &facts);
    let worked = AtomicBool::new(false);
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        engine.early_loads((&frontends, &[rule(RuleCapability::Types)]), &units(), &["A.java".to_owned()]).beside(|| worked.store(true, Ordering::SeqCst));
    }));
    let payload = ran.expect_err("the panic of the load is raised");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"the load stops"));
    assert!(worked.load(Ordering::SeqCst), "the work ran beside it");
}
