use super::*;
use crate::application::rule::related::tests::{DeclaresItsFile, Edges, Kept, Words};
use crate::application::rule::{CachedRun, FrontendSupport};
use crate::domain::rule::{CompiledRule, RuleCapability, RuleMatch, RuleMatcher};
use crate::domain::views::UnitViews;
use std::sync::Arc;
use ward_analysis_api::domain::port::WorkLimit;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisSeverity, FindingDetail, Span, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisFailed, DependencySupport, LanguageFrontend, ParseResult};

pub(super) fn span() -> Span {
    Span::new(1, 1, 1, 2, 0, 1).expect("span")
}

/// Gives a diagnostic for a text that says `broken` and panics on one that says `panic`.
pub(super) struct Parser;

impl LanguageFrontend for Parser {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        assert!(!unit.text().contains("panic"), "the frontend fails");
        let detail = FindingDetail { rule_id: "syntax".to_owned(), severity: AnalysisSeverity::Error, message: "broken".to_owned() };
        let failure = AnalysisFinding::new(detail, Some(unit.path().to_owned()), Some((1, 1))).expect("finding");
        ParseResult { tree: SyntaxNode::leaf("x", span()), diagnostics: unit.text().contains("broken").then_some(failure).into_iter().collect() }
    }
}

/// A rule whose body says what it does: `broken` does not compile; a taint rule reports the calls of
/// the files its unit depends on; `fails` cannot run on a file that calls `trouble`; `tree` reports
/// the kind of the tree of the first of those files; any other reports its id once.
struct Fake(RuleDefinition);

impl CompiledRule for Fake {
    fn definition(&self) -> &RuleDefinition {
        &self.0
    }

    fn is_project(&self) -> bool {
        self.0.body() == "project"
    }

    fn matches(&self, _: &SyntaxNode, unit: &SourceUnit) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        if self.0.body() == "fails" && unit.text().contains("trouble") {
            return Err(AnalysisFailed::new("trouble"));
        }
        Ok(vec![RuleMatch::at(span(), format!("{} in {}", self.0.id(), unit.path()))])
    }

    fn matches_viewed(&self, root: &SyntaxNode, unit: &SourceUnit, views: &UnitViews) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        let Some(flow) = views.flow.as_ref().filter(|_| self.0.capability() == RuleCapability::Taint) else { return self.matches(root, unit) };
        if self.0.body() == "tree" {
            return Ok((!flow.files.is_empty()).then(|| RuleMatch::at(span(), format!("{} sees {}", self.0.id(), flow.files.tree(0).kind))).into_iter().collect());
        }
        let calls = flow.related.iter().flat_map(|graph| graph.blocks()).flat_map(|block| &block.sites);
        Ok(calls.map(|site| RuleMatch::at(span(), format!("{} reads {}", self.0.id(), site.name))).collect())
    }
}

pub(super) struct Matcher;

impl RuleMatcher for Matcher {
    fn compile(&self, definition: &RuleDefinition) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        match definition.body() {
            "broken" => Err(AnalysisFailed::new("broken")),
            _ => Ok(Box::new(Fake(definition.clone()))),
        }
    }
}

pub(super) fn rule(id: &str, language: AnalysisLanguage, capability: RuleCapability, body: &str) -> RuleDefinition {
    RuleDefinition::new(id, [language], capability, AnalysisSeverity::Error, body).expect("rule")
}

fn rules() -> Vec<RuleDefinition> {
    let java = AnalysisLanguage::Java;
    vec![rule("ward:java/calls", java, RuleCapability::Taint, "reads"), rule("ward:java/shape", java, RuleCapability::Syntax, "once"), rule("ward:java/fails", java, RuleCapability::Syntax, "fails")]
}

/// A project of Java files and one cache, where `A.java` depends on `B.java`.
struct Project {
    cache: Kept,
    engine: RuleEngine,
}

impl Project {
    fn new() -> Self {
        let dependencies = DependencySupport { language: AnalysisLanguage::Java, summarizer: Arc::new(DeclaresItsFile), resolver: Arc::new(Edges(vec![("A.java", "B.java")])) };
        let engine = RuleEngine::new(Arc::new(Matcher)).with_dependencies(vec![dependencies]);
        Self { cache: Kept::default(), engine }
    }

    fn frontends() -> [FrontendSupport; 1] {
        let parser = Arc::new(Parser) as Arc<dyn LanguageFrontend>;
        [FrontendSupport::new(AnalysisLanguage::Java, parser).with_flow(Arc::new(Words)).with_capabilities([RuleCapability::Taint])]
    }

    /// A partial run of the `edited` paths, or a full run when there are none.
    fn run(&self, files: &[(&str, &str)], rules: &[RuleDefinition], edited: &[&str]) -> CachedRun {
        let units: Vec<SourceUnit> = files.iter().map(|(path, text)| SourceUnit::new(*path, language(path), *text).expect("unit")).collect();
        run_over((&self.engine, &self.cache), (&units, &Self::frontends()), rules, edited)
    }
}

/// A partial run of the `edited` paths over `units`, or a full run when there are none.
pub(super) fn run_over((engine, cache): (&RuleEngine, &Kept), (units, frontends): (&[SourceUnit], &[FrontendSupport]), rules: &[RuleDefinition], edited: &[&str]) -> CachedRun {
    let inputs = StageInputs { cache, version: "1", release: "1", extra: "", units, frontends };
    let edited: Vec<String> = edited.iter().map(|path| (*path).to_owned()).collect();
    if edited.is_empty() { engine.run_cached(&inputs, rules) } else { engine.run_edited(&inputs, rules, &edited) }
}

fn language(path: &str) -> AnalysisLanguage {
    if path.ends_with(".py") { AnalysisLanguage::Python } else { AnalysisLanguage::Java }
}

pub(super) fn messages(run: &CachedRun) -> Vec<&str> {
    run.result.findings().iter().map(AnalysisFinding::message).collect()
}

pub(super) fn messages_of<'r>(run: &'r CachedRun, path: &str) -> Vec<&'r str> {
    run.result.findings().iter().filter(|finding| finding.file() == Some(path)).map(AnalysisFinding::message).collect()
}

const BEFORE: [(&str, &str); 3] = [("A.java", "main run"), ("B.java", "run load"), ("C.java", "other stop")];
const AFTER: [(&str, &str); 3] = [("A.java", "main run extra"), ("B.java", "run load"), ("C.java", "other stop")];

#[test]
fn an_edited_run_analyses_only_the_edited_file_and_gives_what_a_full_run_gives_for_it() {
    let project = Project::new();
    drop(project.run(&BEFORE, &rules(), &[]));
    let partial = project.run(&AFTER, &rules(), &["A.java"]);
    assert_eq!((partial.analyzed, partial.cached), (1, 0));
    assert_eq!(messages(&partial), messages_of(&Project::new().run(&AFTER, &rules(), &[]), "A.java"));
    assert!(messages(&partial).contains(&"ward:java/calls reads load"), "{:?}", messages(&partial));
}

#[test]
fn a_full_run_takes_what_an_edited_run_analysed_from_the_cache() {
    let project = Project::new();
    drop(project.run(&BEFORE, &rules(), &[]));
    drop(project.run(&AFTER, &rules(), &["A.java"]));
    let full = project.run(&AFTER, &rules(), &[]);
    assert_eq!((full.analyzed, full.cached), (0, 3), "the key of the edited file is the key of a full run");
    assert_eq!(full.result, Project::new().run(&AFTER, &rules(), &[]).result);
}

#[test]
fn an_edited_run_on_a_cold_cache_makes_the_keys_of_a_full_run() {
    let project = Project::new();
    drop(project.run(&BEFORE, &rules(), &["A.java", "C.java"]));
    let full = project.run(&BEFORE, &rules(), &[]);
    assert_eq!((full.analyzed, full.cached), (1, 2));
}

#[test]
fn several_edited_files_are_several_units_and_an_unknown_path_is_none() {
    let project = Project::new();
    let two = project.run(&BEFORE, &rules(), &["C.java", "B.java", "Gone.java"]);
    assert_eq!((two.analyzed, two.cached), (2, 0));
    assert!(messages_of(&two, "A.java").is_empty());
    let none = project.run(&BEFORE, &rules(), &["Gone.java"]);
    assert_eq!((none.analyzed, none.cached), (0, 0));
    assert!(none.result.findings().is_empty());
}

#[test]
fn only_the_rules_of_the_edited_languages_are_prepared() {
    let mut all = rules();
    all.push(rule("ward:python/broken", AnalysisLanguage::Python, RuleCapability::Syntax, "broken"));
    let project = Project::new();
    // No Python frontend is here, so a run that prepares the Python rule says it was not run.
    let python_failure = |run: &CachedRun| run.result.not_run().iter().any(|skipped| skipped.rule_id == "ward:python/broken");
    assert!(!python_failure(&project.run(&BEFORE, &all, &["A.java"])));
    assert!(python_failure(&project.run(&BEFORE, &all, &[])));
    let mut broken = rules();
    broken.push(rule("ward:java/broken", AnalysisLanguage::Java, RuleCapability::Syntax, "broken"));
    let partial = project.run(&BEFORE, &broken, &["A.java"]);
    assert_eq!(partial.result.execution_errors().iter().filter(|error| error.rule_id.as_deref() == Some("ward:java/broken")).count(), 1);
}

/// The paths of the files of `run` that could not be parsed.
fn unparsed(run: &CachedRun) -> Vec<&str> {
    run.result.execution_errors().iter().filter(|error| error.rule_id.is_none() && error.reason == "the unit could not be parsed").filter_map(|error| error.path.as_deref()).collect()
}

const FAILING: [(&str, &str); 4] = [("A.java", "main run"), ("B.java", "run panic"), ("C.java", "other panic"), ("D.java", "other broken")];

#[test]
fn a_file_that_was_not_edited_and_cannot_be_parsed_fails_every_edited_run() {
    let project = Project::new();
    let full = project.run(&FAILING, &rules(), &[]);
    assert_eq!(unparsed(&full), ["B.java", "C.java"]);
    for _ in 0..2 {
        let partial = project.run(&FAILING, &rules(), &["A.java"]);
        assert_eq!(unparsed(&partial), ["B.java", "C.java"]);
        assert!(partial.result.findings().iter().all(|finding| finding.file() == Some("A.java")), "the syntax error of D waits");
    }
    assert_eq!(unparsed(&project.run(&FAILING, &rules(), &["C.java"])), ["B.java", "C.java"], "once each");
    assert_eq!(unparsed(&project.run(&FAILING, &rules(), &["Gone.java"])), ["B.java", "C.java"]);
}

#[test]
fn without_a_rule_that_follows_calls_the_other_files_are_still_checked_through_their_entries() {
    let shape = [rule("ward:java/shape", AnalysisLanguage::Java, RuleCapability::Syntax, "once")];
    let project = Project::new();
    for _ in 0..2 {
        let partial = project.run(&FAILING, &shape, &["A.java"]);
        assert_eq!(unparsed(&partial), unparsed(&project.run(&FAILING, &shape, &[])));
        assert_eq!(unparsed(&partial), ["B.java", "C.java"]);
    }
}

#[test]
fn a_file_of_a_language_that_no_rule_runs_on_is_not_read() {
    let shape = [rule("ward:python/shape", AnalysisLanguage::Python, RuleCapability::Syntax, "once")];
    assert!(unparsed(&Project::new().run(&FAILING, &shape, &["A.java"])).is_empty());
}

#[test]
fn a_rule_that_fails_on_a_file_that_was_not_edited_waits_for_the_full_run() {
    let files = [("A.java", "main run"), ("E.java", "other trouble")];
    let project = Project::new();
    let failed = |run: &CachedRun| run.result.execution_errors().iter().any(|error| error.path.as_deref() == Some("E.java"));
    assert!(!failed(&project.run(&files, &rules(), &["A.java"])));
    assert!(failed(&project.run(&files, &rules(), &["E.java"])));
    assert!(failed(&project.run(&files, &rules(), &[])));
}

/// Sixty Java or TypeScript rules of every shape: ones that report, follow calls, fail, read the
/// tree of a related file, do not compile and are not run.
fn many(language: AnalysisLanguage) -> Vec<RuleDefinition> {
    let shapes = [(RuleCapability::Taint, "reads"), (RuleCapability::Syntax, "once"), (RuleCapability::Syntax, "fails"), (RuleCapability::Syntax, "broken"), (RuleCapability::Dataflow, "once"), (RuleCapability::Taint, "tree")];
    let name = format!("{language:?}").to_lowercase();
    (0..60).map(|at| {
        let (capability, body) = shapes[at % shapes.len()];
        let body = if body == "tree" && language == AnalysisLanguage::Java { "reads" } else { body };
        rule(&format!("ward:{name}/r{at:02}"), language, capability, body)
    }).collect()
}

/// What a run of `edited` over `files` on `threads` threads gives, and what it leaves in the cache.
fn on_threads(threads: usize, language: AnalysisLanguage, files: &[(&str, &str)], edited: &[&str]) -> (CachedRun, BTreeMap<String, String>) {
    let limit = Arc::new(WorkLimit::new(threads).expect("limit"));
    let dependencies = DependencySupport { language, summarizer: Arc::new(DeclaresItsFile), resolver: Arc::new(Edges(vec![("A.java", "B.java")])) };
    let engine = RuleEngine::new(Arc::new(Matcher)).with_work_limit(limit).with_dependencies(vec![dependencies]);
    let parser = Arc::new(Parser) as Arc<dyn LanguageFrontend>;
    let frontends = [FrontendSupport::new(language, parser).with_flow(Arc::new(Words)).with_capabilities([RuleCapability::Taint])];
    let units: Vec<SourceUnit> = files.iter().map(|(path, text)| SourceUnit::new(*path, language, *text).expect("unit")).collect();
    let cache = Kept::default();
    let inputs = StageInputs { cache: &cache, version: "1", release: "1", extra: "", units: &units, frontends: &frontends };
    let rules = many(language);
    let edited: Vec<String> = edited.iter().map(|path| (*path).to_owned()).collect();
    let run = if edited.is_empty() { engine.run_cached(&inputs, &rules) } else { engine.run_edited(&inputs, &rules, &edited) };
    (run, cache.0.into_inner().expect("lock"))
}

#[test]
fn the_rules_of_a_file_give_the_same_outcome_in_groups_on_any_number_of_threads() {
    let files = [("A.java", "main run trouble"), ("B.java", "run load"), ("C.java", "other broken"), ("D.java", "other panic")];
    for language in [AnalysisLanguage::Java, AnalysisLanguage::TypeScript] {
        for edited in [&["A.java"][..], &["A.java", "C.java", "D.java"], &[]] {
            let (alone, entries) = on_threads(1, language, &files, edited);
            assert!(alone.result.execution_errors().len() > 10, "rules fail and do not compile");
            assert!(!alone.result.not_run().is_empty());
            assert_eq!(entries.values().any(|entry| entry == r#"{"reads-trees":true}"#), language == AnalysisLanguage::TypeScript, "{language:?}");
            for threads in [2, 4, 8] {
                let (shared, stored) = on_threads(threads, language, &files, edited);
                assert_eq!((shared.analyzed, shared.cached), (alone.analyzed, alone.cached));
                assert_eq!(shared.result, alone.result, "{language:?} {edited:?} on {threads}");
                assert_eq!(stored, entries, "the same entries, in the same order: {language:?} {edited:?} on {threads}");
            }
        }
    }
}

#[test]
fn an_edited_run_names_the_rules_of_its_languages_that_wait_for_the_full_run() {
    let java = AnalysisLanguage::Java;
    let mut all = rules();
    all.push(rule("ward:java/whole", java, RuleCapability::Syntax, "project"));
    all.push(rule("ward:java/duplicate-code", java, RuleCapability::Syntax, "once"));
    all.push(rule("ward:python/unused-function", AnalysisLanguage::Python, RuleCapability::Syntax, "check = \"unused-definition\""));
    all.push(rule("ward:python/whole", AnalysisLanguage::Python, RuleCapability::Syntax, "project"));
    let project = Project::new();
    let waiting = |run: CachedRun| run.waiting.into_iter().collect::<Vec<_>>();
    assert_eq!(waiting(project.run(&BEFORE, &all, &["A.java"])), ["ward:java/duplicate-code", "ward:java/whole"]);
    assert!(waiting(project.run(&BEFORE, &all, &["Gone.java"])).is_empty());
    assert!(waiting(project.run(&BEFORE, &all, &[])).is_empty());
    let every: Vec<String> = project.engine.waiting_rules(&all).into_iter().collect();
    assert_eq!(every, ["ward:java/duplicate-code", "ward:java/whole", "ward:python/unused-function", "ward:python/whole"]);
}

/// The Java frontend that counts the files it parses, by path.
#[derive(Default)]
struct Counted(std::sync::Mutex<Vec<String>>);

impl LanguageFrontend for Counted {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.0.lock().expect("lock").push(unit.path().to_owned());
        Parser.parse(unit)
    }
}

#[test]
fn an_edited_file_is_parsed_once_for_the_preparation_and_its_rules() {
    let project = Project::new();
    project.run(&BEFORE, &rules(), &[]);
    let counted = Arc::new(Counted::default());
    let parser = Arc::clone(&counted) as Arc<dyn LanguageFrontend>;
    let frontends = [FrontendSupport::new(AnalysisLanguage::Java, parser).with_flow(Arc::new(Words)).with_capabilities([RuleCapability::Taint])];
    let units: Vec<SourceUnit> = AFTER.iter().map(|(path, text)| SourceUnit::new(*path, language(path), *text).expect("unit")).collect();
    let inputs = StageInputs { cache: &project.cache, version: "1", release: "1", extra: "", units: &units, frontends: &frontends };
    let run = project.engine.run_edited(&inputs, &rules(), &["A.java".to_owned()]);
    assert_eq!(run.analyzed, 1);
    let parsed = counted.0.lock().expect("lock");
    assert_eq!(parsed.iter().filter(|path| *path == "A.java").count(), 1, "{parsed:?}");
}

#[test]
fn a_rule_of_a_language_without_files_is_compiled_for_its_errors_and_not_held() {
    let java = AnalysisLanguage::Java;
    let rules = [rule("ward:java/shape", java, RuleCapability::Syntax, "once"), rule("ward:java/all", java, RuleCapability::Syntax, "project"), rule("ward:java/bad", java, RuleCapability::Syntax, "broken")];
    let parser = Arc::new(Parser) as Arc<dyn LanguageFrontend>;
    let support = crate::application::rule::engine::by_language(&[FrontendSupport::new(java, parser)]);
    let mut collector = crate::application::rule::collector::RuleRunCollector::default();
    let prepared = crate::application::rule::prepared::prepare_all(&rules, &[], &support, &Matcher, &mut collector);
    assert_eq!(prepared.iter().map(|rule| rule.rule.is_some()).collect::<Vec<_>>(), [false, true, false], "only the check of the project is held");
    assert_eq!(collector.result().execution_errors().len(), 1, "a rule that does not compile is still an error");
}
