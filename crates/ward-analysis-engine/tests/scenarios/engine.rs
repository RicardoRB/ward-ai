//! The engine around the checks: skipped rules, failures, project rules, suppressions, threads.
use super::common::{FixedFrontend, MemoryCache, branch, forbidden, leaf, support, unit};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::AnalysisLanguage::{Java, Python};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisLanguage, AnalysisSeverity, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_api::domain::port::{
    AnalysisFailed, FilePhase, FileWork, FindingSuppression, LanguageFrontend, ParseResult, ProjectHides,
    SuppressionDeclared,
    WorkLimit,
};
use ward_analysis_api::domain::ir::Certainty;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::application::rule::{
    BodyError, BuiltCheck, CheckFactory, CheckProvider, CheckRegistry, DeclarativeRuleMatcher,
    FixtureTypeFacts, FrontendSupport, RuleEngine, StageInputs,
};
use ward_analysis_engine::domain::check::{FileSummaries, ProjectCheck, RuleCheck};
use ward_analysis_engine::domain::rule::{
    CompiledRule, FactNeed, ProjectFiles, ProjectMatch, RuleCapability, RuleDefinition, RuleExecutionError,
    RuleMatch, RuleMatcher,
};

fn tree() -> SyntaxNode {
    branch("file", vec![leaf("NAME", "x", 1, 1)])
}

fn frontend(paths: &[&str]) -> Arc<FixedFrontend> {
    Arc::new(
        paths
            .iter()
            .fold(FixedFrontend::default(), |f, p| f.with(p, tree(), vec![])),
    )
}

fn rule_of(
    id: &str,
    language: AnalysisLanguage,
    capability: RuleCapability,
    body: &str,
) -> RuleDefinition {
    RuleDefinition::new(id, [language], capability, AnalysisSeverity::Warning, body).expect("rule")
}

#[test]
fn a_rule_whose_language_or_capability_has_no_frontend_is_reported_as_not_run() {
    let frontend = frontend(&["a.py"]);
    let rules = [
        forbidden("ward:java/zzz", Java, &["NAME"], ""),
        rule_of("ward:python/aaa", Python, RuleCapability::Dataflow, ""),
        forbidden("ward:python/ok", Python, &["NAME"], ""),
    ];
    let result = super::common::engine().run(
        &[unit("a.py", Python, "x")],
        &[support(Python, &frontend)],
        &rules,
    );
    let skipped: Vec<_> = result
        .not_run()
        .iter()
        .map(|n| (n.rule_id.as_str(), n.missing))
        .collect();
    assert_eq!(
        skipped,
        [
            ("ward:java/zzz", RuleCapability::Syntax),
            ("ward:python/aaa", RuleCapability::Dataflow)
        ]
    );
    assert_eq!(result.findings().len(), 1);
}

/// A matcher whose rules fail: `ward:python/broken` does not compile, `ward:python/fails` does not run.
struct Failing(DeclarativeRuleMatcher);

struct FailsToRun(RuleDefinition);

impl CompiledRule for FailsToRun {
    fn definition(&self) -> &RuleDefinition {
        &self.0
    }

    fn matches(
        &self,
        _root: &SyntaxNode,
        _unit: &SourceUnit,
    ) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        Err(AnalysisFailed::new("boom"))
    }
}

impl RuleMatcher for Failing {
    fn compile(
        &self,
        definition: &RuleDefinition,
    ) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        match definition.id() {
            "ward:python/broken" => Err(AnalysisFailed::new("no")),
            "ward:python/fails" => Ok(Box::new(FailsToRun(definition.clone()))),
            _ => self.0.compile(definition),
        }
    }
}

#[test]
fn a_rule_that_cannot_compile_or_run_is_an_error_and_the_run_goes_on() {
    let frontend = frontend(&["b.py", "a.py"]);
    let rules = [
        rule_of("ward:python/broken", Python, RuleCapability::Syntax, ""),
        rule_of("ward:python/fails", Python, RuleCapability::Syntax, ""),
        forbidden("ward:python/ok", Python, &["NAME"], ""),
    ];
    let matcher = Failing(DeclarativeRuleMatcher::new(CheckRegistry::empty()));
    let result = RuleEngine::new(Arc::new(matcher)).run(
        &[unit("b.py", Python, "x"), unit("a.py", Python, "x")],
        &[support(Python, &frontend)],
        &rules,
    );
    let error = |rule: &str, path: Option<&str>, reason: &str| RuleExecutionError {
        rule_id: Some(rule.to_owned()),
        path: path.map(str::to_owned),
        reason: reason.to_owned(),
    };
    assert_eq!(
        result.execution_errors(),
        [
            error("ward:python/broken", None, "the rule could not be compiled"),
            error("ward:python/fails", Some("a.py"), "the rule could not run"),
            error("ward:python/fails", Some("b.py"), "the rule could not run"),
        ]
    );
    assert_eq!(result.findings().len(), 2);
}

struct Counting;

impl ProjectCheck for Counting {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        trees
            .keys()
            .map(|path| ProjectMatch {
                path: path.clone(),
                span: None,
                message: format!("of {}", trees.len()),
            })
            .collect()
    }
}

/// Reads a summary of each file, the text of its tree, and reports it with how many it joined.
struct Words;

/// The first line of every summary `Words` writes.
const WORDS: &str = "words-1\n";

impl ProjectCheck for Words {
    fn project(&self, _trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    fn summaries(&self) -> Option<&dyn FileSummaries> {
        Some(self)
    }
}

impl FileSummaries for Words {
    fn summarize(&self, root: &SyntaxNode) -> String {
        format!("{WORDS}{}", root.fields.get("text").map_or("", String::as_str))
    }

    fn is_readable(&self, summary: &str) -> bool {
        summary.starts_with(WORDS)
    }

    fn join(&self, summaries: &BTreeMap<String, String>) -> Vec<ProjectMatch> {
        summaries
            .iter()
            .map(|(path, summary)| ProjectMatch {
                path: path.clone(),
                span: None,
                message: format!("{} of {}", summary.trim_start_matches(WORDS), summaries.len()),
            })
            .collect()
    }
}

/// Parses a file to one token holding its text, so an edit changes the tree; a text that starts
/// with `!` does not parse. Counts parses.
#[derive(Default)]
struct Echo(AtomicUsize);

impl LanguageFrontend for Echo {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.0.fetch_add(1, Ordering::SeqCst);
        let diagnostics = if unit.text().starts_with('!') {
            vec![super::common::finding("syntax", unit.path(), 1, "broken")]
        } else {
            Vec::new()
        };
        ParseResult { tree: leaf("NAME", unit.text(), 1, 1), diagnostics }
    }
}

/// A project run of the summary rules of Python through one cache, with the parses it made.
#[derive(Default)]
struct Stored {
    echo: Arc<Echo>,
    cache: MemoryCache,
}

impl Stored {
    fn supports(&self) -> [FrontendSupport; 1] {
        [FrontendSupport::new(Python, Arc::clone(&self.echo) as Arc<dyn LanguageFrontend>)]
    }

    /// The findings of `rule` over `units` with the engine `release` and the stage `version`, and
    /// how many files were parsed for them.
    fn run_as(&self, rule: &RuleDefinition, units: &[SourceUnit], release: &str, version: &str) -> (Vec<AnalysisFinding>, usize) {
        let supports = self.supports();
        let inputs = StageInputs { cache: &self.cache, version, release, extra: "", units, frontends: &supports };
        let before = self.echo.0.load(Ordering::SeqCst);
        let (found, _) = provider_engine().run_project_cached(&inputs, std::slice::from_ref(rule), &ProjectFiles::empty());
        (found, self.echo.0.load(Ordering::SeqCst) - before)
    }

    /// Like `run_as` with one release, at a `version` that a test changes to run the stage again
    /// over the same files, since its outcome is cached too.
    fn run(&self, units: &[SourceUnit], version: &str) -> (Vec<AnalysisFinding>, usize) {
        self.run_as(&words("ward:python/words"), units, "1", version)
    }

    /// Damages the stored summaries with `change`, which gets the entry of one; how many it did.
    fn damage(&self, change: impl Fn(&str) -> String) -> usize {
        self.cache.rewrite(|value| value.contains(WORDS).then(|| change(value)))
    }
}

fn words(id: &str) -> RuleDefinition {
    rule_of(id, Python, RuleCapability::Syntax, "check = \"project-words\"")
}

fn messages(found: &[AnalysisFinding]) -> Vec<(&str, &str)> {
    found.iter().map(|finding| (finding.file().unwrap_or(""), finding.message())).collect()
}

fn two_files() -> [SourceUnit; 2] {
    [unit("a.py", Python, "one"), unit("b.py", Python, "two")]
}

#[test]
fn an_edit_parses_only_the_edited_file_of_a_summary_check_and_finds_what_a_cold_run_finds() {
    let stored = Stored::default();
    let (cold, parsed) = stored.run(&two_files(), "v1");
    assert_eq!((messages(&cold), parsed), (vec![("a.py", "one of 2"), ("b.py", "two of 2")], 2));
    let edited = [unit("a.py", Python, "one"), unit("b.py", Python, "three")];
    let (warm, parsed) = stored.run(&edited, "v1");
    assert_eq!(parsed, 1, "only the edited file is parsed");
    assert_eq!(warm, Stored::default().run(&edited, "v1").0);
    assert_eq!(messages(&warm), [("a.py", "one of 2"), ("b.py", "three of 2")]);
    let uncached = provider_engine().run_project(&edited, &stored.supports(), &[words("ward:python/words")]);
    assert_eq!(uncached, warm);
}

#[test]
fn a_renamed_file_is_summarized_again_since_the_frontend_reads_the_path() {
    let stored = Stored::default();
    stored.run(&two_files(), "v1");
    let renamed = [unit("c.py", Python, "one"), unit("b.py", Python, "two")];
    let (found, parsed) = stored.run(&renamed, "v1");
    assert_eq!((messages(&found), parsed), (vec![("b.py", "two of 2"), ("c.py", "one of 2")], 1));
}

#[test]
fn two_paths_with_one_text_have_two_entries() {
    let stored = Stored::default();
    let twins = [unit("a.py", Python, "one"), unit("b.py", Python, "one")];
    assert_eq!(stored.run(&twins, "v1").1, 2);
    assert_eq!(stored.damage(str::to_owned), 2);
}

#[test]
fn a_stored_summary_that_is_cut_altered_or_unreadable_is_built_and_written_again() {
    let stored = Stored::default();
    let (cold, _) = stored.run(&two_files(), "v1");
    let damages: [fn(&str) -> String; 3] = [
        |entry| entry[..entry.len() - 1].to_owned(),
        |entry| entry.replace(WORDS, "words-2\n"),
        // A whole entry, as another version of the check would have written it.
        |_| format!("{}\n3:old", ward_analysis_api::application::sha256("3:old")),
    ];
    for (round, damage) in damages.into_iter().enumerate() {
        assert_eq!(stored.damage(damage), 2);
        let (again, parsed) = stored.run(&two_files(), &format!("damaged {round}"));
        assert_eq!((&again, parsed), (&cold, 2), "round {round}");
        let (after, parsed) = stored.run(&two_files(), &format!("repaired {round}"));
        assert_eq!((&after, parsed), (&cold, 0), "round {round}");
    }
}

#[test]
fn summaries_are_built_again_for_another_release_or_rule_body_but_not_for_another_version() {
    let stored = Stored::default();
    let rule = words("ward:python/words");
    stored.run_as(&rule, &two_files(), "1", "v1");
    assert_eq!(stored.run_as(&rule, &two_files(), "1", "v2").1, 0);
    assert_eq!(stored.run_as(&rule, &two_files(), "2", "v3").1, 2);
    let changed = rule_of("ward:python/words", Python, RuleCapability::Syntax, "check = \"project-words\"\n# changed");
    assert_eq!(stored.run_as(&changed, &two_files(), "2", "v4").1, 2);
}

#[test]
fn a_file_that_does_not_parse_is_left_out_of_the_summaries_and_gets_no_entry() {
    let stored = Stored::default();
    let units = [unit("a.py", Python, "one"), unit("b.py", Python, "!two")];
    let (found, parsed) = stored.run(&units, "v1");
    assert_eq!((messages(&found), parsed), (vec![("a.py", "one of 1")], 2));
    assert_eq!(stored.damage(str::to_owned), 1, "one summary is stored");
    let (again, parsed) = stored.run(&units, "v2");
    assert_eq!((again, parsed), (found, 1), "the broken file is read again");
}

#[test]
fn a_summary_check_and_a_tree_check_of_one_language_both_report_in_rule_order() {
    let stored = Stored::default();
    let tree = rule_of("ward:python/fact", Python, RuleCapability::Syntax, "check = \"project-fact\"");
    let summary = words("ward:python/words");
    for rules in [[tree.clone(), summary.clone()], [summary, tree]] {
        let found = provider_engine().run_project(&two_files(), &stored.supports(), &rules);
        let ids: Vec<&str> = found.iter().map(AnalysisFinding::rule_id).collect();
        let [first, second] = rules.each_ref().map(RuleDefinition::id);
        assert_eq!(ids, [first, first, second, second]);
    }
}

/// Reports each manifest of the project at the first file, to show that the files reach the check.
struct Manifests;

impl ProjectCheck for Manifests {
    fn project(&self, _trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        let first = trees.keys().next().cloned().unwrap_or_default();
        files
            .paths()
            .map(|path| ProjectMatch {
                path: first.clone(),
                span: None,
                message: format!("{path}={}", files.text(path).unwrap_or_default()),
            })
            .collect()
    }
}

struct FirstToken;

impl RuleCheck for FirstToken {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        vec![RuleMatch::at(root.span, "first")]
    }
}

/// Reports a name whose type the facts know, as a rule that reads types does; with no fact it is silent.
struct ReadsType;

impl RuleCheck for ReadsType {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&["NAME"], &[FactKind::Type])
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        root.children
            .iter()
            .filter(|node| node.kind == "NAME" && types.type_of(&node.span).is_some())
            .map(|node| RuleMatch::at(node.span, "known"))
            .collect()
    }
}

struct Provider;

impl CheckProvider for Provider {
    fn name(&self) -> &str {
        "TestProvider"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        BTreeMap::from([
            (
                "project-fact".to_owned(),
                CheckFactory::new(|_| Ok(BuiltCheck::Project(Box::new(Counting)))),
            ),
            (
                "project-words".to_owned(),
                CheckFactory::new(|_| Ok(BuiltCheck::Project(Box::new(Words)))),
            ),
            (
                "manifests".to_owned(),
                CheckFactory::new(|_| Ok(BuiltCheck::Project(Box::new(Manifests)))),
            ),
            (
                "reads-type".to_owned(),
                CheckFactory::new(|_| Ok(BuiltCheck::Unit(Box::new(ReadsType)))),
            ),
            (
                "first-token".to_owned(),
                CheckFactory::new(|_| Ok(BuiltCheck::Unit(Box::new(FirstToken)))),
            ),
            (
                "odd".to_owned(),
                CheckFactory::new(|_| Err(BodyError::WrongType)),
            ),
            (
                "invalid".to_owned(),
                CheckFactory::new(|_| Err(BodyError::Invalid("no good".to_owned()))),
            ),
        ])
    }
}

fn provider_engine() -> RuleEngine {
    let registry = CheckRegistry::new(vec![Box::new(Provider)]).expect("registry");
    RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)))
}

#[test]
fn a_project_rule_runs_once_over_the_files_of_its_language_after_the_file_rules() {
    let frontend = frontend(&["a.py", "b.py", "A.java"]);
    let project = rule_of(
        "ward:python/fact",
        Python,
        RuleCapability::Syntax,
        "check = \"project-fact\"",
    );
    let unit_rule = rule_of(
        "ward:python/first",
        Python,
        RuleCapability::Syntax,
        "check = \"first-token\"",
    );
    let units = [
        unit("a.py", Python, "x"),
        unit("b.py", Python, "x"),
        unit("A.java", Java, "x"),
    ];
    let supports = [support(Python, &frontend), support(Java, &frontend)];
    let engine = provider_engine();
    let rules = [project, unit_rule];
    let result = engine.run(&units, &supports, &rules);
    let per_file: Vec<_> = result
        .findings()
        .iter()
        .map(|f| (f.file().unwrap_or(""), f.rule_id()))
        .collect();
    assert_eq!(
        per_file,
        [("a.py", "ward:python/first"), ("b.py", "ward:python/first")]
    );
    let whole = engine.run_project(&units, &supports, &rules);
    let shown: Vec<_> = whole
        .iter()
        .map(|f| (f.file().unwrap_or(""), f.message(), f.line()))
        .collect();
    assert_eq!(shown, [("a.py", "of 2", None), ("b.py", "of 2", None)]);
}

#[test]
fn a_project_rule_reads_the_manifest_files_it_is_given() {
    let frontend = frontend(&["a.py"]);
    let rule = rule_of(
        "ward:python/manifests",
        Python,
        RuleCapability::Syntax,
        "check = \"manifests\"",
    );
    let units = [unit("a.py", Python, "x")];
    let supports = [support(Python, &frontend)];
    let engine = provider_engine();
    let rules = [rule];
    assert!(engine.run_project(&units, &supports, &rules).is_empty());
    let texts = BTreeMap::from([("package.json".to_owned(), "{}".to_owned())]);
    let files = ProjectFiles::new(texts);
    let whole = engine.run_project_with_files(&units, &supports, &rules, &files);
    let shown: Vec<_> = whole
        .iter()
        .map(|f| (f.file().unwrap_or(""), f.message()))
        .collect();
    assert_eq!(shown, [("a.py", "package.json={}")]);
}

#[test]
fn a_check_that_rejects_its_body_makes_the_rule_unusable() {
    let frontend = frontend(&["a.py"]);
    let rules = [
        rule_of(
            "ward:python/odd",
            Python,
            RuleCapability::Syntax,
            "check = \"odd\"",
        ),
        rule_of(
            "ward:python/invalid",
            Python,
            RuleCapability::Syntax,
            "check = \"invalid\"",
        ),
        rule_of(
            "ward:python/notoml",
            Python,
            RuleCapability::Syntax,
            "check = [",
        ),
    ];
    let result = provider_engine().run(
        &[unit("a.py", Python, "x")],
        &[support(Python, &frontend)],
        &rules,
    );
    assert_eq!(result.execution_errors().len(), 3);
    assert!(result.findings().is_empty());
}

struct HidesLineOne;

struct Declared;

impl SuppressionDeclared for Declared {
    fn hides(&self, rule_id: &str, span: &Span) -> bool {
        rule_id == "ward:python/names" && span.start_line() == 1
    }
}

impl FindingSuppression for HidesLineOne {
    fn read(&self, _unit: &SourceUnit, _tree: &SyntaxNode) -> Box<dyn SuppressionDeclared> {
        Box::new(Declared)
    }
}

#[test]
fn a_finding_that_the_file_declares_acceptable_is_dropped() {
    let frontend = frontend(&["a.py"]);
    let hidden = support(Python, &frontend).with_suppression(Arc::new(HidesLineOne));
    let rules = [
        forbidden("ward:python/names", Python, &["NAME"], ""),
        forbidden("ward:python/other", Python, &["NAME"], ""),
    ];
    let result = super::common::engine().run(&[unit("a.py", Python, "x")], &[hidden], &rules);
    let left: Vec<_> = result.findings().iter().map(|f| f.rule_id()).collect();
    assert_eq!(left, ["ward:python/other"]);
}

/// Hides every finding in a file that another unit of the run names.
struct NamedByAnother;

impl FindingSuppression for NamedByAnother {
    fn read(&self, _unit: &SourceUnit, _tree: &SyntaxNode) -> Box<dyn SuppressionDeclared> {
        Box::new(Declared)
    }

    fn project(&self, units: &[SourceUnit]) -> ProjectHides {
        let named: Vec<String> = units.iter().map(|unit| unit.text().to_owned()).collect();
        Box::new(move |finding| finding.file().is_some_and(|file| named.iter().any(|n| n == file)))
    }
}

#[test]
fn a_finding_that_the_other_files_declare_acceptable_is_dropped() {
    let frontend = frontend(&["a.py", "b.py"]);
    let hidden = support(Python, &frontend).with_suppression(Arc::new(NamedByAnother));
    let rules = [forbidden("ward:python/other", Python, &["NAME"], "")];
    let units = [unit("a.py", Python, "b.py"), unit("b.py", Python, "x")];
    let result = super::common::engine().run(&units, std::slice::from_ref(&hidden), &rules);
    let files: Vec<_> = result.findings().iter().map(|f| f.file()).collect();
    assert_eq!(files, [Some("a.py")]);
    let all = super::common::run_cached(&super::common::engine(), &units, std::slice::from_ref(&hidden), &rules, &super::common::MemoryCache::default(), "0")
        .result;
    assert_eq!(all.findings().len(), 2, "a cached run leaves the project suppression to the caller");
    let kept = RuleEngine::without_declared(all.findings().to_vec(), &units, &[hidden]);
    assert_eq!(kept, result.findings());
}

/// Declares the code of `a.py` test code itself, and every finding of the file `b.py` test code for the project.
struct MarksTestCode;

struct TestCodeOf(bool);

impl SuppressionDeclared for TestCodeOf {
    fn hides(&self, _rule_id: &str, _span: &Span) -> bool {
        false
    }

    fn is_test_code(&self, _span: &Span) -> bool {
        self.0
    }
}

impl FindingSuppression for MarksTestCode {
    fn read(&self, unit: &SourceUnit, _tree: &SyntaxNode) -> Box<dyn SuppressionDeclared> {
        Box::new(TestCodeOf(unit.path() == "a.py"))
    }

    fn project_test_code(&self, _units: &[SourceUnit]) -> ProjectHides {
        Box::new(|finding| finding.file() == Some("b.py"))
    }
}

#[test]
fn a_finding_in_test_code_the_file_declares_is_marked_and_kept_and_the_mark_survives_the_cache() {
    let frontend = frontend(&["a.py", "b.py", "c.py"]);
    let marking = support(Python, &frontend).with_suppression(Arc::new(MarksTestCode));
    let rules = [forbidden("ward:python/other", Python, &["NAME"], "")];
    let units = [unit("a.py", Python, "x"), unit("b.py", Python, "x"), unit("c.py", Python, "x")];
    let expected = [("a.py".to_owned(), true), ("b.py".to_owned(), true), ("c.py".to_owned(), false)];
    let marks = |findings: &[ward_analysis_api::domain::ir::AnalysisFinding]| -> Vec<(String, bool)> {
        findings.iter().map(|f| (f.file().unwrap_or_default().to_owned(), f.is_test_code())).collect()
    };
    let run = super::common::engine().run(&units, std::slice::from_ref(&marking), &rules);
    assert_eq!(marks(run.findings()), expected);
    let cache = super::common::MemoryCache::default();
    let cold = super::common::run_cached(&super::common::engine(), &units, std::slice::from_ref(&marking), &rules, &cache, "0").result;
    let warm = super::common::run_cached(&super::common::engine(), &units, std::slice::from_ref(&marking), &rules, &cache, "0").result;
    assert_eq!(marks(cold.findings()), [("a.py".to_owned(), true), ("b.py".to_owned(), false), ("c.py".to_owned(), false)]);
    assert_eq!(warm.findings(), cold.findings(), "the cached run reads the flag back");
    let project = RuleEngine::without_declared(warm.findings().to_vec(), &units, &[marking]);
    assert_eq!(marks(&project), expected, "the caller of a cached run marks the files the project declares");
}

#[test]
fn a_rule_with_test_code_skip_loses_its_match_in_test_code_and_keeps_it_elsewhere() {
    let frontend = frontend(&["a.py", "c.py"]);
    let marking = support(Python, &frontend).with_suppression(Arc::new(MarksTestCode));
    let rules = [
        forbidden("ward:python/skips", Python, &["NAME"], "test-code = \"skip\"\n"),
        forbidden("ward:python/keeps", Python, &["NAME"], ""),
        forbidden("ward:python/keeps-explicitly", Python, &["NAME"], "test-code = \"keep\"\n"),
    ];
    let units = [unit("a.py", Python, "x"), unit("c.py", Python, "x")];
    let run = super::common::engine().run(&units, std::slice::from_ref(&marking), &rules);
    assert!(run.execution_errors().is_empty(), "{:?}", run.execution_errors());
    let found: Vec<(&str, &str, bool)> = run
        .findings()
        .iter()
        .map(|f| (f.rule_id(), f.file().unwrap_or_default(), f.is_test_code()))
        .collect();
    assert_eq!(
        found,
        [
            ("ward:python/keeps", "a.py", true),
            ("ward:python/keeps-explicitly", "a.py", true),
            ("ward:python/keeps", "c.py", false),
            ("ward:python/keeps-explicitly", "c.py", false),
            ("ward:python/skips", "c.py", false),
        ]
    );
}

#[test]
fn a_test_code_value_other_than_keep_or_skip_makes_the_rule_unusable() {
    let rule = forbidden("ward:python/odd", Python, &["NAME"], "test-code = \"drop\"\n");
    let matcher = DeclarativeRuleMatcher::new(CheckRegistry::empty());
    let error = matcher.compile(&rule).err().expect("refused");
    assert!(error.to_string().contains("test-code must be keep or skip"), "{error}");
}

/// Counts the rules it times, the files it is told are done, the files of the run and the files
/// parsed, and keeps the names of the phases.
#[derive(Default)]
struct Timer(AtomicUsize, AtomicUsize, AtomicUsize, AtomicUsize, std::sync::Mutex<Vec<String>>);

impl FileWork for Timer {
    fn run(&self, _path: &str, phase: FilePhase, _label: &str, work: &mut dyn FnMut()) {
        if phase == FilePhase::Analysis {
            self.0.fetch_add(1, Ordering::SeqCst);
        } else {
            self.3.fetch_add(1, Ordering::SeqCst);
        }
        work();
    }

    fn begin(&self, files: usize) {
        self.2.store(files, Ordering::SeqCst);
    }

    fn done(&self, _path: &str, _started: std::time::Instant, _cached: bool) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }

    fn phase(&self, name: &str, _started: std::time::Instant) {
        self.4.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(name.to_owned());
    }
}

#[test]
fn many_threads_give_the_serial_result_and_every_rule_on_every_file_is_timed() {
    let paths: Vec<String> = (0..24).map(|n| format!("f{n:02}.py")).collect();
    let names: Vec<&str> = paths.iter().map(String::as_str).collect();
    let frontend = frontend(&names);
    let units: Vec<SourceUnit> = paths.iter().map(|p| unit(p, Python, "x")).collect();
    let rules = [
        forbidden("ward:python/a", Python, &["NAME"], ""),
        forbidden("ward:python/b", Python, &["NAME"], ""),
    ];
    let supports = [support(Python, &frontend)];
    let matcher = Arc::new(DeclarativeRuleMatcher::new(CheckRegistry::empty()));
    let serial = RuleEngine::new(matcher.clone()).run(&units, &supports, &rules);
    let timer = Arc::new(Timer::default());
    let limit = Arc::new(WorkLimit::new(4).expect("limit"));
    let parallel =
        RuleEngine::with_limit(matcher, limit).with_file_work(timer.clone() as Arc<dyn FileWork>);
    assert_eq!(parallel.limit().threads(), 4);
    let result = parallel.run(&units, &supports, &rules);
    assert_eq!(result, serial);
    assert_eq!(result.findings().len(), 48);
    assert_eq!(timer.0.load(Ordering::SeqCst), 48);
    assert_eq!((timer.1.load(Ordering::SeqCst), timer.2.load(Ordering::SeqCst)), (24, 24), "every file is done once");
    assert_eq!(timer.3.load(Ordering::SeqCst), 24, "every file is parsed once, timed apart from its rules");
    assert_eq!(*timer.4.lock().unwrap_or_else(std::sync::PoisonError::into_inner), ["rules"]);
}

#[test]
fn a_frontend_the_run_does_not_know_leaves_the_unit_alone() {
    let frontend = frontend(&["a.py"]);
    let rules = [forbidden("ward:python/a", Python, &["NAME"], "")];
    let result = super::common::engine().run(&[unit("a.py", Python, "x")], &[], &rules);
    assert!(result.findings().is_empty());
    assert_eq!(result.not_run().len(), 1);
    assert_eq!(frontend.parses(), 0);
    let _ = frontend as Arc<dyn LanguageFrontend>;
}

/// #992: the project-wide stage reads its findings from the cache when nothing it reads changed.
#[test]
fn a_cached_project_stage_parses_nothing_and_an_edit_runs_it_again() {
    let frontend = frontend(&["a.py", "b.py"]);
    let rules = [rule_of(
        "ward:python/fact",
        Python,
        RuleCapability::Syntax,
        "check = \"project-fact\"",
    )];
    let units = [unit("a.py", Python, "x"), unit("b.py", Python, "x")];
    let supports = [support(Python, &frontend)];
    let engine = provider_engine();
    let cache = MemoryCache::default();
    let stage = |units: &[SourceUnit], extra: &str| {
        engine.cached_stage(&cache, ("0.13.0", "project"), &[&rules], units, extra, || {
            (engine.run_project(units, &supports, &rules), Vec::new())
        })
    };
    let (cold, _, hit) = stage(&units, "");
    assert!(!hit && !cold.is_empty());
    let parsed = frontend.parses();
    assert!(parsed > 0, "the cold stage parses the files");
    let (warm, _, hit) = stage(&units, "");
    assert!(hit, "the unchanged stage is read from the cache");
    assert_eq!(warm, cold, "the cached findings equal the cold ones");
    assert_eq!(frontend.parses(), parsed, "a cached stage parses nothing");
    let edited = [unit("a.py", Python, "x "), unit("b.py", Python, "x")];
    assert!(!stage(&edited, "").2, "an edited file runs the stage again");
    assert!(!stage(&units, "manifest").2, "a changed manifest runs it again");
    assert!(stage(&units, "").2, "the first inputs are still cached");
}

/// #992: each language's project rules are cached on their own, so an edit to a Python file runs
/// no parse over the Java files.
#[test]
fn an_edit_to_one_language_leaves_the_cached_project_rules_of_another_untouched() {
    let python = frontend(&["a.py"]);
    let java = frontend(&["A.java"]);
    let rule = |id: &str, language| rule_of(id, language, RuleCapability::Syntax, "check = \"project-fact\"");
    let rules = [rule("ward:python/fact", Python), rule("ward:java/fact", Java)];
    let supports = [support(Python, &python), support(Java, &java)];
    let engine = provider_engine();
    let cache = MemoryCache::default();
    let run = |units: &[SourceUnit]| {
        let inputs = StageInputs { cache: &cache, version: "0.13.0", release: "0.13.0", extra: "", units, frontends: &supports };
        engine.run_project_cached(&inputs, &rules, &ProjectFiles::empty()).0
    };
    let units = [unit("a.py", Python, "x"), unit("A.java", Java, "x")];
    let cold = run(&units);
    assert_eq!(cold.len(), 2);
    let (python_parses, java_parses) = (python.parses(), java.parses());
    assert!(python_parses > 0 && java_parses > 0);
    assert_eq!(run(&units), cold, "the cached run equals the cold one");
    assert_eq!((python.parses(), java.parses()), (python_parses, java_parses), "nothing is parsed when nothing changed");
    let edited = [unit("a.py", Python, "x "), unit("A.java", Java, "x")];
    assert_eq!(run(&edited).len(), 2);
    assert!(python.parses() > python_parses, "the edited language runs again");
    assert_eq!(java.parses(), java_parses, "the untouched language parses nothing");
}

/// The findings of the `reads-type` rule on `x` (line 1, column 1), with `facts` as the facts of the
/// frontend, if any.
fn type_reading_run(facts: Option<&str>) -> Vec<(Certainty, usize, usize)> {
    let frontend = frontend(&["a.py"]);
    let rule = rule_of(
        "ward:python/reads-type",
        Python,
        RuleCapability::Types,
        "check = \"reads-type\"\nmessage = \"the type of {value} is wrong\"\n",
    );
    let mut support = support(Python, &frontend);
    if let Some(json) = facts {
        support = support.with_type_facts(Arc::new(FixtureTypeFacts::parse(json).expect("facts")));
    }
    let result = provider_engine().run(&[unit("a.py", Python, "x")], &[support], &[rule]);
    assert!(result.not_run().is_empty() && result.execution_errors().is_empty());
    result
        .findings()
        .iter()
        .map(|finding| (finding.certainty(), finding.line().unwrap_or(0), finding.column().unwrap_or(0)))
        .collect()
}

#[test]
fn a_types_rule_on_a_frontend_with_no_type_facts_runs_and_stays_silent() {
    assert!(type_reading_run(None).is_empty());
}

#[test]
fn a_types_rule_with_an_empty_fact_set_stays_silent() {
    assert!(type_reading_run(Some("{}")).is_empty());
}

#[test]
fn a_types_rule_reports_high_where_the_type_is_known() {
    assert_eq!(type_reading_run(Some(r#"{"1:1": {"type": {"name": "int"}}}"#)), [(Certainty::High, 1, 1)]);
}

#[test]
fn a_types_rule_stays_silent_where_a_resolver_answered_other_spans_only() {
    assert!(type_reading_run(Some(r#"{"9:9": {"type": {"name": "int"}}}"#)).is_empty());
}

#[test]
fn a_project_rule_whose_files_another_project_rule_of_the_same_check_reads_does_not_run_twice() {
    let frontend = frontend(&["a.py", "A.java"]);
    let python = rule_of("ward:python/fact", Python, RuleCapability::Syntax, "check = \"project-fact\"");
    let java = rule_of("ward:java/fact", Java, RuleCapability::Syntax, "check = \"project-fact\"");
    let units = [unit("a.py", Python, "x"), unit("A.java", Java, "x")];
    let supports = [support(Python, &frontend), support(Java, &frontend).with_project_languages([Python])];
    let whole = provider_engine().run_project(&units, &supports, &[python, java]);
    let shown: Vec<_> = whole.iter().map(|f| (f.rule_id(), f.file().unwrap_or(""), f.message())).collect();
    assert_eq!(shown, [("ward:java/fact", "A.java", "of 2"), ("ward:java/fact", "a.py", "of 2")]);
}
