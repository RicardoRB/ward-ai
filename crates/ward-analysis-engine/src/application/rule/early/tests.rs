use super::*;
use crate::application::rule::related::tests::Kept;
use crate::application::rule::{RuleEngine, StageInputs};
use crate::domain::rule::{CompiledRule, FactNeed, RuleCapability, RuleMatch, RuleMatcher};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, AnalysisSeverity, FindingDetail, Span, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisFailed, LanguageFrontend, ParseResult, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

struct Parser;

impl LanguageFrontend for Parser {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        let detail = FindingDetail { rule_id: "syntax".to_owned(), severity: AnalysisSeverity::Error, message: "broken".to_owned() };
        let failure = AnalysisFinding::new(detail, Some(unit.path().to_owned()), Some((1, 1))).expect("finding");
        let tree = SyntaxNode::leaf("x", Span::new(1, 1, 1, 2, 0, 1).expect("span"));
        ParseResult { tree, diagnostics: unit.text().contains("broken").then_some(failure).into_iter().collect() }
    }
}

/// A rule that reads types when its body says `types`, resolutions when it says `names`, and does
/// not compile when it says anything else.
struct Reads(RuleDefinition);

impl CompiledRule for Reads {
    fn definition(&self) -> &RuleDefinition {
        &self.0
    }

    fn matches(&self, _: &SyntaxNode, _: &SourceUnit) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        Ok(Vec::new())
    }

    fn needs(&self) -> FactNeed {
        let kind = if self.0.body() == "names" { FactKind::Resolution } else { FactKind::Type };
        FactNeed { node_kinds: BTreeSet::from(["x".to_owned()]), facts: BTreeSet::from([kind]) }
    }
}

struct Matcher;

impl RuleMatcher for Matcher {
    fn compile(&self, definition: &RuleDefinition) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        match definition.body() {
            "types" | "names" => Ok(Box::new(Reads(definition.clone()))),
            _ => Err(AnalysisFailed::new("none")),
        }
    }
}

/// Which file's facts were worked out ahead, of which kinds, and whether the load had ended.
type Ahead = (String, BTreeSet<FactKind>, bool);

/// Facts that give a load for any unit asked about, count the asks and the ended loads and note what
/// is worked out ahead.
#[derive(Default)]
struct Loads {
    asked: AtomicUsize,
    ended: Arc<AtomicBool>,
    fails: bool,
    answer_fails: bool,
    ahead: Mutex<Vec<Ahead>>,
}

impl TypeFacts for Loads {
    fn facts_in(&self, _: &SourceUnit, _: Option<&SyntaxNode>, _: &[Span], _: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        assert!(!self.answer_fails, "the answer stops");
        Arc::new(UnitTypeFacts::default())
    }

    fn work_ahead(&self, unit: &SourceUnit, kinds: &BTreeSet<FactKind>) {
        assert!(!self.answer_fails, "the answer stops");
        self.ahead.lock().unwrap_or_else(PoisonError::into_inner).push((unit.path().to_owned(), kinds.clone(), self.ended.load(Ordering::SeqCst)));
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
    reading(capability, "types")
}

fn reading(capability: RuleCapability, body: &str) -> RuleDefinition {
    RuleDefinition::new(&format!("ward:java/{body}"), [AnalysisLanguage::Java], capability, AnalysisSeverity::Error, body).expect("rule")
}

/// An engine of `threads` threads, and the frontends of Java with `facts`.
fn engine(threads: usize, facts: &Arc<Loads>) -> (RuleEngine, Vec<FrontendSupport>) {
    let engine = RuleEngine::new(Arc::new(Matcher)).with_work_limit(Arc::new(WorkLimit::new(threads).expect("limit")));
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

/// What is worked out ahead for a check of `A.java` with `rules`.
fn worked_ahead(rules: &[RuleDefinition]) -> Vec<Ahead> {
    let facts = Arc::new(Loads::default());
    let (engine, frontends) = engine(2, &facts);
    engine.early_loads((&frontends, rules), &units(), &["A.java".to_owned()]).beside(|| ());
    facts.ahead.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

#[test]
fn once_loaded_the_kinds_that_the_rules_read_are_worked_out_for_the_edited_file() {
    let (names, types) = (reading(RuleCapability::Types, "names"), reading(RuleCapability::Types, "types"));
    let ahead = |kinds: &[FactKind]| vec![("A.java".to_owned(), kinds.iter().copied().collect(), true)];
    assert_eq!(worked_ahead(std::slice::from_ref(&names)), ahead(&[FactKind::Resolution]));
    assert_eq!(worked_ahead(std::slice::from_ref(&types)), ahead(&[FactKind::Type]));
    let broken = reading(RuleCapability::Types, "broken");
    assert_eq!(worked_ahead(&[names, types, broken]), ahead(&[FactKind::Resolution, FactKind::Type]));
}

/// A check after an edit of `A.java` as `text`, whose facts panic whenever an answer is worked out.
fn checked_with_failing_answers(text: &str) -> std::thread::Result<usize> {
    let facts = Arc::new(Loads { answer_fails: true, ..Loads::default() });
    let (engine, frontends) = engine(2, &facts);
    let units = [SourceUnit::new("A.java", AnalysisLanguage::Java, text).expect("unit")];
    let (rules, edited) = ([rule(RuleCapability::Types)], ["A.java".to_owned()]);
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        engine.early_loads((&frontends, &rules), &units, &edited).beside(|| {
            let inputs = StageInputs { cache: &Kept::default(), version: "1", release: "1", extra: "", units: &units, frontends: &frontends };
            engine.run_edited(&inputs, &rules, &edited).analyzed
        })
    }))
}

#[test]
fn an_answer_that_panics_ahead_fails_the_run_only_when_the_rules_ask_about_the_file() {
    let asked = checked_with_failing_answers("class A {}");
    assert_eq!(asked.expect_err("the run asks and fails").downcast_ref::<&str>(), Some(&"the answer stops"));
    // No rule runs on a file that does not parse, so only the thread of the early load asks.
    assert_eq!(checked_with_failing_answers("broken").expect("the run passes"), 1);
}
