//! The ports' default behaviour, the caches and the work limit.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use ward_analysis_api::application::{CachedScopes, CachedTypeFacts, LastScopes, sha256};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{
    AnalysisFailed, FilePhase, FileWork, LanguageFrontend, NoScopes, ParseResult, ProjectContext,
    ScopeAnalysis, TypeFacts, UntimedFileWork, WorkLimit, phase, time,
};
use ward_analysis_api::domain::scope::UnitScopes;
use ward_analysis_api::domain::types::{FactKind, SpanFacts, TypeRef, UnitTypeFacts};

fn span() -> Span {
    Span::new(1, 1, 1, 2, 0, 1).unwrap()
}

fn unit(text: &str) -> SourceUnit {
    SourceUnit::new("a.py", AnalysisLanguage::Python, text).unwrap()
}

fn tree() -> SyntaxNode {
    SyntaxNode::leaf("module", span())
}

#[derive(Default)]
struct Counting {
    calls: AtomicUsize,
}

impl ScopeAnalysis for Counting {
    fn analyze(&self, _unit: &SourceUnit, _tree: &SyntaxNode) -> Arc<UnitScopes> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Arc::new(UnitScopes::empty())
    }

    fn builtins(&self, _environments: &BTreeSet<String>) -> BTreeSet<String> {
        BTreeSet::from(["len".to_owned()])
    }

    fn project_digest(&self) -> String {
        "digest".to_owned()
    }

    fn creates_dom_from_jsx(&self, _unit: &SourceUnit, _tree: &SyntaxNode) -> bool {
        true
    }

    fn project_class_bases(&self) -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([("A".to_owned(), vec!["B".to_owned()])])
    }
}

struct Frontend;

impl LanguageFrontend for Frontend {
    fn parse(&self, _unit: &SourceUnit) -> ParseResult {
        ParseResult { tree: tree(), diagnostics: Vec::new() }
    }
}

#[test]
fn scopes_are_built_once_for_the_same_language_path_and_text() {
    let inner = Arc::new(Counting::default());
    let cached = CachedScopes::new(inner.clone());
    let first = cached.analyze(&unit("x = 1"), &tree());
    let again = cached.analyze(&unit("x = 1"), &tree());
    assert!(Arc::ptr_eq(&first, &again));
    cached.analyze(&unit("x = 2"), &tree());
    assert_eq!(inner.calls.load(Ordering::SeqCst), 2);
    assert_eq!(cached.builtins(&BTreeSet::new()).len(), 1);
    assert_eq!(cached.project_digest(), "digest");
    assert!(cached.creates_dom_from_jsx(&unit("x"), &tree()));
    assert_eq!(cached.project_class_bases()["A"], ["B"]);
}

#[test]
fn the_last_scopes_are_remembered_until_another_file_is_analysed() {
    let inner = Arc::new(Counting::default());
    let last = LastScopes::new(inner.clone());
    let first = last.analyze(&unit("x = 1"), &tree());
    assert!(Arc::ptr_eq(&first, &last.analyze(&unit("x = 1"), &tree())));
    last.analyze(&unit("x = 2"), &tree());
    last.analyze(&unit("x = 1"), &tree());
    assert_eq!(inner.calls.load(Ordering::SeqCst), 3);
    assert_eq!(last.builtins(&BTreeSet::new()).len(), 1);
    assert_eq!(last.project_digest(), "digest");
    assert!(last.creates_dom_from_jsx(&unit("x"), &tree()));
    assert_eq!(last.project_class_bases()["A"], ["B"]);
}

#[test]
fn a_cache_over_a_project_free_analysis_stays_as_it_is() {
    let project = ProjectContext::new(vec![unit("x")], BTreeMap::new(), Arc::new(Frontend), Arc::new(WorkLimit::serial()));
    assert!(CachedScopes::new(Arc::new(Counting::default())).for_project(&project).is_none());
    assert!(LastScopes::new(Arc::new(Counting::default())).for_project(&project).is_none());
    assert!(NoScopes.for_project(&project).is_none());
    assert_eq!(NoScopes.project_digest(), "");
    assert!(!NoScopes.creates_dom_from_jsx(&unit("x"), &tree()));
    assert!(NoScopes.project_class_bases().is_empty());
    assert!(NoScopes.builtins(&BTreeSet::new()).is_empty());
    assert_eq!(NoScopes.analyze(&unit("x"), &tree()).scopes().len(), 2);
    assert_eq!(project.frontend.parse(&project.units[0]).tree.kind, "module");
}

struct Projected;

impl ScopeAnalysis for Projected {
    fn analyze(&self, _unit: &SourceUnit, _tree: &SyntaxNode) -> Arc<UnitScopes> {
        Arc::new(UnitScopes::empty())
    }

    fn builtins(&self, _environments: &BTreeSet<String>) -> BTreeSet<String> {
        BTreeSet::new()
    }

    fn for_project(&self, _project: &ProjectContext) -> Option<Arc<dyn ScopeAnalysis>> {
        Some(Arc::new(Counting::default()))
    }
}

#[test]
fn a_cache_over_a_project_analysis_caches_the_project_one() {
    let project = ProjectContext::new(Vec::new(), BTreeMap::new(), Arc::new(Frontend), Arc::new(WorkLimit::serial()));
    let scoped = CachedScopes::new(Arc::new(Projected)).for_project(&project).unwrap();
    assert_eq!(scoped.project_digest(), "digest");
    let last = LastScopes::new(Arc::new(Projected)).for_project(&project).unwrap();
    assert_eq!(last.project_digest(), "digest");
}

struct Facts {
    calls: AtomicUsize,
}

impl TypeFacts for Facts {
    fn facts_of(
        &self,
        _unit: &SourceUnit,
        spans: &[Span],
        _kinds: &BTreeSet<FactKind>,
    ) -> Arc<UnitTypeFacts> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let known = SpanFacts { ty: Some(TypeRef::of("int").unwrap()), ..SpanFacts::default() };
        Arc::new(UnitTypeFacts::new(BTreeMap::from([(UnitTypeFacts::key(&spans[0]), known)])))
    }
}

#[test]
fn type_facts_are_asked_once_and_the_default_types_of_uses_the_facts() {
    let inner = Arc::new(Facts { calls: AtomicUsize::new(0) });
    let cached = CachedTypeFacts::new(inner.clone(), "classpath");
    let kinds = BTreeSet::from([FactKind::Type]);
    cached.facts_of(&unit("a"), &[span()], &kinds);
    cached.facts_of(&unit("a"), &[span()], &kinds);
    assert_eq!(inner.calls.load(Ordering::SeqCst), 1);
    cached.facts_of(&unit("a"), &[span()], &BTreeSet::from([FactKind::Call]));
    assert_eq!(inner.calls.load(Ordering::SeqCst), 2);
    let other = Span::new(2, 2, 2, 3, 5, 6).unwrap();
    let types = cached.types_of(&unit("a"), &[span(), other]);
    assert_eq!(types.types.len(), 1);
    assert_eq!(types.types[&span()], "int");
}

#[test]
fn type_facts_are_remembered_for_the_file_a_thread_asked_about_last_and_not_for_the_files_before() {
    let inner = Arc::new(Facts { calls: AtomicUsize::new(0) });
    let cached = CachedTypeFacts::new(inner.clone(), "classpath");
    let kinds = BTreeSet::from([FactKind::Type]);
    cached.facts_of(&unit("a"), &[span()], &kinds);
    cached.facts_of(&unit("b"), &[span()], &kinds);
    cached.facts_of(&unit("b"), &[span()], &kinds);
    assert_eq!(inner.calls.load(Ordering::SeqCst), 2, "the file asked about last is answered from memory");
    cached.facts_of(&unit("a"), &[span()], &kinds);
    assert_eq!(inner.calls.load(Ordering::SeqCst), 3, "a file the thread moved on from is asked again, not held for the run");
}

#[test]
fn each_thread_keeps_the_answers_of_its_own_file() {
    let inner = Arc::new(Facts { calls: AtomicUsize::new(0) });
    let cached = Arc::new(CachedTypeFacts::new(inner.clone(), "classpath"));
    let kinds = BTreeSet::from([FactKind::Type]);
    cached.facts_of(&unit("a"), &[span()], &kinds);
    let other = Arc::clone(&cached);
    let elsewhere = BTreeSet::from([FactKind::Type]);
    std::thread::spawn(move || other.facts_of(&unit("b"), &[span()], &elsewhere)).join().unwrap();
    cached.facts_of(&unit("a"), &[span()], &kinds);
    assert_eq!(inner.calls.load(Ordering::SeqCst), 2, "the other thread's file did not push this thread's out");
}

#[test]
fn sha256_is_lowercase_hex() {
    assert_eq!(
        sha256("abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(sha256("").len(), 64);
}

#[test]
fn a_failure_keeps_its_cause() {
    use std::error::Error;
    let plain = AnalysisFailed::new("boom");
    assert!(plain.source().is_none());
    let caused = AnalysisFailed::caused_by("outer", plain);
    assert_eq!(caused.to_string(), "outer");
    assert_eq!(caused.source().map(ToString::to_string), Some("boom".to_owned()));
}

struct Recording(Mutex<Vec<String>>);

impl FileWork for Recording {
    fn run(&self, path: &str, phase: FilePhase, label: &str, work: &mut dyn FnMut()) {
        self.0.lock().unwrap().push(format!("{path} {phase:?} {label}"));
        work();
    }

    fn phase(&self, name: &str, _started: std::time::Instant) {
        self.0.lock().unwrap().push(format!("phase {name}"));
    }
}

struct Skipping;

impl FileWork for Skipping {
    fn run(&self, _path: &str, _phase: FilePhase, _label: &str, _work: &mut dyn FnMut()) {}
}

#[test]
fn timed_work_returns_its_value_through_the_file_work() {
    let recording = Recording(Mutex::new(Vec::new()));
    assert_eq!(time(&recording, "a.py", FilePhase::Parse, "parse", || 7), Some(7));
    assert_eq!(recording.0.lock().unwrap().as_slice(), ["a.py Parse parse"]);
    assert_eq!(time(&UntimedFileWork, "a", FilePhase::Analysis, "x", || "v"), Some("v"));
    assert_eq!(time(&Skipping, "a", FilePhase::Analysis, "x", || 1), None);
    assert_eq!(phase(&recording, "discovery", || 5), 5);
    assert_eq!(recording.0.lock().unwrap().last().map(String::as_str), Some("phase discovery"));
    assert_eq!(phase(&Skipping, "rules", || 6), 6, "a phase runs whatever the file work does");
    let mut waited = false;
    UntimedFileWork.waiting(&mut || waited = true);
    assert!(waited);
}

#[test]
fn a_work_limit_needs_a_thread() {
    assert!(WorkLimit::new(0).is_none());
    assert_eq!(WorkLimit::new(3).unwrap().threads(), 3);
    assert_eq!(WorkLimit::serial().threads(), 1);
}

#[test]
fn map_keeps_the_order_of_the_items_and_never_exceeds_the_permits() {
    let limit = WorkLimit::new(3).unwrap();
    let running = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let items: Vec<usize> = (0..20).collect();
    let doubled = limit.map(&items, |item| {
        let now = running.fetch_add(1, Ordering::SeqCst) + 1;
        peak.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(2));
        running.fetch_sub(1, Ordering::SeqCst);
        item * 2
    });
    assert_eq!(doubled, items.iter().map(|i| i * 2).collect::<Vec<_>>());
    assert!(peak.load(Ordering::SeqCst) <= 3);
    assert!(limit.map(&Vec::<usize>::new(), |item| *item).is_empty());
}

#[test]
fn a_thread_that_holds_a_permit_lends_it_while_it_maps() {
    let limit = WorkLimit::serial();
    let inner = limit.holding(|| limit.map(&[1, 2, 3], |item| item + 1));
    assert_eq!(inner, [2, 3, 4]);
    assert_eq!(limit.holding(|| 5), 5);
}

#[test]
#[should_panic(expected = "item failed")]
fn a_failed_item_ends_the_call() {
    let limit = WorkLimit::new(2).unwrap();
    let items: Vec<usize> = (0..50).collect();
    limit.map(&items, |item| {
        assert_ne!(*item, 3, "item failed");
        *item
    });
}
