//! The type facts of a unit are asked once for the rules that read the same kinds of fact, and
//! each rule sees the facts of the spans it asked about only.
use super::common::{FixedFrontend, MemoryCache, branch, leaf, run_cached, support, unit};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use ward_analysis_api::domain::ir::AnalysisLanguage::Python;
use ward_analysis_api::domain::ir::{AnalysisSeverity, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, MoreFacts, SpanFacts, TypeRef, UnitTypeFacts};
use ward_analysis_engine::application::rule::{
    BuiltCheck, CheckFactory, CheckProvider, CheckRegistry, DeclarativeRuleMatcher, RuleBody, RuleEngine,
};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleCapability, RuleDefinition, RuleMatch};

/// The spans and kinds of each call.
type Calls = Vec<(Vec<Span>, BTreeSet<FactKind>)>;

/// Facts that know every span they are asked about and record each call.
struct Recording {
    alone: bool,
    calls: Mutex<Calls>,
    /// The kinds of each call to work ahead.
    ahead: Mutex<Vec<BTreeSet<FactKind>>>,
}

impl TypeFacts for Recording {
    fn facts_in(&self, _: &SourceUnit, _: Option<&SyntaxNode>, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        self.calls.lock().expect("calls").push((spans.to_vec(), kinds.clone()));
        let known = |span: &Span| {
            let ty = kinds.contains(&FactKind::Type).then(|| TypeRef::of("T").expect("type"));
            (UnitTypeFacts::key(span), SpanFacts { ty, more: MoreFacts { thrown_complete: true, ..MoreFacts::default() }.into(), ..SpanFacts::default() })
        };
        Arc::new(UnitTypeFacts::new(spans.iter().map(known).collect()))
    }

    fn answers_spans_alone(&self) -> bool {
        self.alone
    }

    fn work_ahead(&self, _: &SourceUnit, kinds: &BTreeSet<FactKind>) {
        self.ahead.lock().expect("ahead").push(kinds.clone());
    }
}

/// [`Recording`] facts that parse the unit for a caller that gives no tree.
struct Parsing {
    frontend: Arc<FixedFrontend>,
    recorded: Recording,
}

impl TypeFacts for Parsing {
    fn facts_in(&self, unit: &SourceUnit, tree: Option<&SyntaxNode>, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        match tree {
            Some(tree) => assert_eq!(tree.children.len(), 3, "the tree of the unit"),
            None => drop(self.frontend.parse(unit)),
        }
        self.recorded.facts_of(unit, spans, kinds)
    }
}

/// Reports every node of the tree that has a fact, whatever the rule asked about.
struct Seen {
    need: FactNeed,
}

impl RuleCheck for Seen {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        self.need.clone()
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let nodes = root.children.iter().filter(|node| types.thrown_complete(&node.span));
        nodes.map(|node| RuleMatch::at(node.span, format!("{} type={}", node.kind, types.type_of(&node.span).is_some()))).collect()
    }
}

struct Provider;

impl CheckProvider for Provider {
    fn name(&self) -> &str {
        "SeenProvider"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        let build = |body: &RuleBody| {
            let kinds = body.required("kinds")?;
            let kinds: Vec<&str> = kinds.split(' ').collect();
            let fact = if body.required("fact")? == "type" { FactKind::Type } else { FactKind::Call };
            Ok(BuiltCheck::Unit(Box::new(Seen { need: FactNeed::of(&kinds, &[fact]) })))
        };
        BTreeMap::from([("seen".to_owned(), CheckFactory::new(build))])
    }
}

/// The calls that rules with these node kinds and facts make on one unit, and what each reports.
fn run(alone: bool, needs: &[(&str, &str)]) -> (Calls, Vec<Vec<String>>) {
    run_on(1, alone, needs)
}

/// [`run`] on `threads` threads: with more threads than the one file, its rules run in groups.
fn run_on(threads: usize, alone: bool, needs: &[(&str, &str)]) -> (Calls, Vec<Vec<String>>) {
    let tree = branch("file", vec![leaf("NAME", "x", 1, 1), leaf("CALL", "y", 1, 3), leaf("NAME", "z", 1, 5)]);
    let frontend = Arc::new(FixedFrontend::default().with("a.py", tree, vec![]));
    let facts = Arc::new(Recording { alone, calls: Mutex::default(), ahead: Mutex::default() });
    let rules: Vec<RuleDefinition> = needs
        .iter()
        .enumerate()
        .map(|(index, (kinds, fact))| {
            let body = format!("check = \"seen\"\nkinds = \"{kinds}\"\nfact = \"{fact}\"\n");
            RuleDefinition::new(&format!("ward:python/seen-{index}"), [Python], RuleCapability::Types, AnalysisSeverity::Error, &body).expect("rule")
        })
        .collect();
    let registry = CheckRegistry::new(vec![Box::new(Provider)]).expect("registry");
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry))).with_work_limit(Arc::new(WorkLimit::new(threads).expect("limit")));
    let units = [unit("a.py", Python, "x y z")];
    let supports = [support(Python, &frontend).with_type_facts(facts.clone())];
    let result = run_cached(&engine, &units, &supports, &rules, &MemoryCache::default(), "1").result;
    assert!(result.execution_errors().is_empty() && result.not_run().is_empty());
    let seen = rules
        .iter()
        .map(|rule| result.findings().iter().filter(|f| f.rule_id() == rule.id()).map(|f| f.message().to_owned()).collect())
        .collect();
    let calls = facts.calls.lock().expect("calls").clone();
    let union: BTreeSet<FactKind> = calls.iter().flat_map(|(_, kinds)| kinds.iter().copied()).collect();
    let ahead = if threads > 1 { vec![union] } else { Vec::new() };
    assert_eq!(*facts.ahead.lock().expect("ahead"), ahead, "the rules that run in groups have every kind worked ahead, once");
    (calls, seen)
}

#[test]
fn many_rules_that_read_the_same_kinds_of_fact_ask_for_them_once_for_a_unit() {
    let needs = [("NAME", "type"), ("CALL", "type"), ("NAME CALL", "type"), ("NAME", "type")];
    let (calls, seen) = run(true, &needs);
    assert_eq!(calls.len(), 1, "one call for the unit, not one for each rule: {calls:?}");
    assert_eq!(calls[0].0.iter().map(Span::start_column).collect::<Vec<_>>(), [1, 3, 5]);
    let names = ["NAME type=true", "NAME type=true"];
    assert_eq!(seen[0], names, "a rule sees no fact that only another rule asked about");
    assert_eq!(seen[1], ["CALL type=true"]);
    assert_eq!(seen[2], ["NAME type=true", "CALL type=true", "NAME type=true"]);
    assert_eq!(seen[3], names);
}

#[test]
fn a_rule_sees_no_kind_of_fact_that_it_did_not_ask_for() {
    let (calls, seen) = run(true, &[("NAME", "type"), ("NAME", "call"), ("CALL", "call")]);
    assert_eq!(calls.len(), 2, "one call for each set of kinds: {calls:?}");
    assert_eq!(seen[0], ["NAME type=true", "NAME type=true"]);
    assert_eq!(seen[1], ["NAME type=false", "NAME type=false"]);
    assert_eq!(seen[2], ["CALL type=false"]);
}

#[test]
fn facts_that_depend_on_the_other_spans_are_shared_only_between_rules_with_the_same_need() {
    let (calls, seen) = run(false, &[("NAME", "type"), ("CALL", "type"), ("NAME", "type")]);
    let columns: Vec<Vec<usize>> = calls.iter().map(|(spans, _)| spans.iter().map(Span::start_column).collect()).collect();
    assert_eq!(columns, [vec![1, 5], vec![3]]);
    assert_eq!(seen[1], ["CALL type=true"]);
    assert_eq!(seen[0], seen[2]);
}

#[test]
fn the_groups_of_one_file_share_its_facts_so_each_is_asked_once() {
    let needs: Vec<(&str, &str)> = [("NAME", "type"), ("CALL", "call"), ("NAME CALL", "type")].into_iter().cycle().take(120).collect();
    let (calls, seen) = run_on(4, true, &needs);
    assert_eq!(calls.len(), 2, "one call for each set of kinds, whatever the groups: {calls:?}");
    assert_eq!(seen, run(true, &needs).1, "the groups report what one pass reports");
}

#[test]
fn rules_whose_nodes_are_the_same_spans_share_one_answer_even_when_their_needs_differ() {
    let (calls, seen) = run(false, &[("NAME", "type"), ("NAME ABSENT", "type")]);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(seen[0], seen[1]);
}

#[test]
fn a_file_whose_rules_ask_for_several_answers_is_parsed_once() {
    let tree = branch("file", vec![leaf("NAME", "x", 1, 1), leaf("CALL", "y", 1, 3), leaf("NAME", "z", 1, 5)]);
    let frontend = Arc::new(FixedFrontend::default().with("a.py", tree, vec![]));
    let facts = Arc::new(Parsing { frontend: Arc::clone(&frontend), recorded: Recording { alone: true, calls: Mutex::default(), ahead: Mutex::default() } });
    let rules: Vec<RuleDefinition> = ["type", "call"]
        .iter()
        .map(|fact| {
            let body = format!("check = \"seen\"\nkinds = \"NAME\"\nfact = \"{fact}\"\n");
            RuleDefinition::new(&format!("ward:python/{fact}"), [Python], RuleCapability::Types, AnalysisSeverity::Error, &body).expect("rule")
        })
        .collect();
    let registry = CheckRegistry::new(vec![Box::new(Provider)]).expect("registry");
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry))).with_work_limit(Arc::new(WorkLimit::serial()));
    let supports = [support(Python, &frontend).with_type_facts(facts.clone())];
    let result = run_cached(&engine, &[unit("a.py", Python, "x y z")], &supports, &rules, &MemoryCache::default(), "1").result;
    assert_eq!(result.findings().len(), 4);
    assert_eq!(facts.recorded.calls.lock().expect("calls").len(), 2);
    assert_eq!(frontend.parses(), 1);
}

/// Facts whose work ahead fails.
struct Failing;

impl TypeFacts for Failing {
    fn facts_in(&self, _: &SourceUnit, _: Option<&SyntaxNode>, _: &[Span], _: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        Arc::new(UnitTypeFacts::default())
    }

    fn work_ahead(&self, _: &SourceUnit, _: &BTreeSet<FactKind>) {
        panic!("no facts ahead");
    }
}

/// A run of one rule that reads types on two threads over `a.py`, which `frontend` may not parse.
fn run_failing(frontend: FixedFrontend) -> Vec<String> {
    let body = "check = \"seen\"\nkinds = \"NAME\"\nfact = \"type\"\n";
    let rule = RuleDefinition::new("ward:python/seen", [Python], RuleCapability::Types, AnalysisSeverity::Error, body).expect("rule");
    let registry = CheckRegistry::new(vec![Box::new(Provider)]).expect("registry");
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry))).with_work_limit(Arc::new(WorkLimit::new(2).expect("limit")));
    let supports = [support(Python, &Arc::new(frontend)).with_type_facts(Arc::new(Failing))];
    let result = run_cached(&engine, &[unit("a.py", Python, "x")], &supports, &[rule], &MemoryCache::default(), "1").result;
    result.execution_errors().iter().map(|error| error.reason.clone()).collect()
}

#[test]
fn a_panic_of_the_work_ahead_is_raised_to_the_run() {
    let tree = branch("file", vec![leaf("NAME", "x", 1, 1)]);
    let failed = std::panic::catch_unwind(|| run_failing(FixedFrontend::default().with("a.py", tree, vec![])));
    assert_eq!(failed.expect_err("the panic").downcast_ref::<&str>(), Some(&"no facts ahead"));
}

#[test]
fn a_file_that_does_not_parse_has_nothing_worked_ahead() {
    assert!(!run_failing(FixedFrontend::default()).is_empty(), "the file is reported");
}
