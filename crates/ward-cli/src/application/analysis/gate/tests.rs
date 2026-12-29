use super::*;
use crate::domain::partial::Focus;
use super::selection::unknown;
use super::run::{typed_by_rules, with_types};
use super::skipped::known_verdict;
use crate::application::analysis::{LanguageTypeFacts, TooLarge};
use crate::domain::gate::{FileCounts, SkippedFile};
use std::collections::BTreeSet;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisFinding, SourceUnit};
use ward_analysis_api::domain::port::AnalysisCache;
use ward_analysis_engine::application::selection::RuleSet;
use ward_analysis_engine::domain::rule::{ProjectFiles, RuleExecutionError, RuleRunResult};
use crate::application::analysis::{ProjectManifests, RuleConfigurationFiles, SourceUnits};
use ward_native_gates::domain::target_version::TargetVersions;
use crate::domain::config::WardError;
use std::cell::RefCell;
use std::collections::BTreeMap;
use crate::domain::project::{BuildTool, Framework, Language};
use std::path::PathBuf;
use std::sync::Arc;
use crate::application::analysis::AnalysisCaches;
use crate::domain::project_suppression::ProjectSuppression;
use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity, FindingDetail};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult};
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, CheckProvider, CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine};
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_engine::application::selection::RuleConfigFile;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

/// Parses every file into one leaf, which is all a project check needs here.
struct OneLeaf;

impl LanguageFrontend for OneLeaf {
    fn parse(&self, _: &SourceUnit) -> ParseResult {
        ParseResult { tree: SyntaxNode::leaf("x", Span::new(1, 1, 1, 1, 0, 0).expect("span")), diagnostics: Vec::new() }
    }
}

struct Sources(Result<Vec<SourceUnit>, String>);

impl SourceUnits for Sources {
    fn read(&self, _: &Path, _: &[AnalysisLanguage]) -> Result<Vec<SourceUnit>, WardError> {
        self.0.clone().map_err(WardError)
    }
}

/// The manifests of a project: the names asked for are recorded, and the read fails with `Err`.
struct Manifests(Result<ProjectFiles, String>, RefCell<Vec<BTreeSet<String>>>);

impl ProjectManifests for Manifests {
    fn read(&self, _: &Path, names: &BTreeSet<String>) -> Result<ProjectFiles, WardError> {
        self.1.borrow_mut().push(names.clone());
        self.0.clone().map_err(WardError)
    }
}

/// Reports each manifest it is given at the first file.
struct EachManifest;

impl ProjectCheck for EachManifest {
    fn project(&self, _: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    fn project_with_files(&self, trees: &BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let first = trees.keys().next().cloned().unwrap_or_default();
        files.paths().map(|path| ProjectMatch { path: first.clone(), span: None, message: path.to_owned() }).collect()
    }
}

struct EachManifestProvider;

impl CheckProvider for EachManifestProvider {
    fn name(&self) -> &str {
        "EachManifest"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        BTreeMap::from([("each-manifest".to_owned(), CheckFactory::new(|_| Ok(BuiltCheck::Project(Box::new(EachManifest)))))])
    }
}

struct NoTargets;

impl TargetVersions for NoTargets {
    fn detect(&self, _: &Path, _: AnalysisLanguage, _: &str) -> Option<u32> {
        None
    }
}

struct NoCaches;

impl AnalysisCaches for NoCaches {
    fn open(&self, _: &Path, _: &crate::domain::config::CacheSettings) -> Arc<dyn AnalysisCache> {
        struct Nothing;
        impl AnalysisCache for Nothing {
            fn read(&self, _: &str) -> Option<String> {
                None
            }
            fn write(&self, _: &str, _: &str) {}
        }
        Arc::new(Nothing)
    }
}

struct Configuration(Option<(String, String)>);

impl RuleConfigurationFiles for Configuration {
    fn read(&self, _: &Path, _: Option<&str>) -> Option<RuleConfigFile> {
        self.0.as_ref().map(|(name, text)| RuleConfigFile::parse(name, text))
    }
}

fn rule(id: &str) -> RuleDefinition {
    RuleDefinition::new(id, [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"x\"").expect("rule")
}

fn toolkit(errors: &[&str]) -> Rc<RuleToolkit> {
    Rc::new(RuleToolkit {
        naming_files: Vec::new(),
        engine: RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(CheckRegistry::empty()))),
        frontends: Vec::<FrontendSupport>::new(),
        catalog: vec![rule("ward:python/a"), rule("ward:python/b")],
        catalog_errors: errors.iter().map(|e| (*e).to_owned()).collect(),
        faults: Default::default(),
        dependencies: Vec::new(),
        type_facts: Vec::new(),
        caches: Box::new(NoCaches),
        version: "test".to_owned(),
        targets: Box::new(NoTargets),
    })
}

fn gate(settings: AnalysisSettings, errors: &[&str], units: Result<Vec<SourceUnit>, String>, file: Option<(&str, &str)>) -> GateResult {
    let configuration = file.map(|(name, text)| (name.to_owned(), text.to_owned()));
    let files = (Rc::new(Sources(units)) as Rc<dyn SourceUnits>, Rc::new(Configuration(configuration)) as Rc<dyn RuleConfigurationFiles>);
    let gate = AnalysisGate::new("ward", settings, &Focus::Project, toolkit(errors), files);
    assert_eq!(gate.name(), "ward");
    gate.execute(&Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None))
}

fn settings(rules: &[&str], unsupported: &[&str]) -> AnalysisSettings {
    AnalysisSettings {
        rules: rules.iter().map(|r| (*r).to_owned()).collect(),
        rules_file: None,
        unsupported: unsupported.iter().map(|r| (*r).to_owned()).collect(),
        ..AnalysisSettings::default()
    }
}

#[test]
fn rule_files_that_could_not_be_read_are_a_configuration_error() {
    let result = gate(settings(&[], &[]), &["broken.toml: bad"], Ok(Vec::new()), None);
    assert_eq!((result.status, result.stderr.as_str()), (GateStatus::ExecutionError, "broken.toml: bad"));
}

#[test]
fn a_key_the_rust_build_cannot_honour_makes_the_gate_unavailable() {
    let result = gate(settings(&[], &["layers", "cycles"]), &[], Ok(Vec::new()), None);
    assert_eq!(result.status, GateStatus::Unavailable);
    assert!(result.stderr.contains("layers, cycles"), "{}", result.stderr);
}

#[test]
fn a_rules_list_and_a_rules_file_together_are_a_problem() {
    let result = gate(settings(&["ward:python/a"], &[]), &[], Ok(Vec::new()), Some(("ward-rules.toml", "")));
    assert_eq!(result.status, GateStatus::ExecutionError);
    assert!(result.stderr.contains("the list is set in ward.toml and ward-rules.toml exists"), "{}", result.stderr);
}

#[test]
fn an_unknown_rule_id_names_the_known_ones() {
    let result = gate(settings(&["ward:python/zzz"], &[]), &[], Ok(Vec::new()), None);
    assert_eq!(result.status, GateStatus::ExecutionError);
    assert!(result.stderr.contains("Rule id 'ward:python/zzz' of check 'ward' is not a known analysis rule. Known rules: [ward:python/a, ward:python/b]."), "{}", result.stderr);
    assert_eq!(unknown("c", "x", &[]), "Rule id 'x' of check 'c' is not a known analysis rule. No analysis rules are installed.");
}

#[test]
fn a_rules_file_that_cannot_be_parsed_is_reported() {
    let result = gate(settings(&[], &[]), &[], Ok(Vec::new()), Some(("ward-rules.toml", "this is not toml")));
    assert_eq!(result.status, GateStatus::ExecutionError);
    assert!(result.stderr.contains("ward-rules.toml"), "{}", result.stderr);
}

#[test]
fn a_project_that_cannot_be_listed_is_an_execution_error() {
    let result = gate(settings(&[], &[]), &[], Err("cannot list".to_owned()), None);
    assert_eq!((result.status, result.summary.as_deref()), (GateStatus::ExecutionError, Some("cannot list")));
}

#[test]
fn rules_without_a_frontend_are_not_run_and_never_pass() {
    let result = gate(settings(&["ward:python/a"], &[]), &[], Ok(Vec::new()), None);
    assert_eq!(result.status, GateStatus::Unavailable);
    assert_eq!(result.summary.as_deref(), Some("1 rule(s) not run, 0 file(s) analysed, 0 read from the cache"));
}

/// A finding of `ward:python/a` at the start of `file`.
fn finding_in(file: &str) -> AnalysisFinding {
    let detail = FindingDetail { rule_id: "ward:python/a".to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
    AnalysisFinding::new(detail, Some(file.to_owned()), Some((1, 1))).expect("finding")
}

/// The sources and rule files of a project with none.
fn no_files() -> (Rc<dyn SourceUnits>, Rc<dyn RuleConfigurationFiles>) {
    (Rc::new(Sources(Ok(Vec::new()))), Rc::new(Configuration(None)))
}

/// What `finding` leaves of a run once the project comments of `unit` are weighed under `settings`.
fn honored(settings: AnalysisSettings, finding: &AnalysisFinding, unit: &SourceUnit) -> (RuleRunResult, Vec<crate::application::analysis::suppressed::Suppressed>) {
    let run = RuleRunResult::new(vec![finding.clone()], Vec::new(), Vec::new());
    AnalysisGate::new("ward", settings, &Focus::Project, toolkit(&[]), no_files()).honoring(run, std::slice::from_ref(unit))
}

#[test]
fn focus_keeps_only_the_findings_in_the_edited_files() {
    let finding = finding_in;
    let files = no_files();
    let focused = AnalysisGate::new("ward", settings(&[], &[]), &Focus::Analyse(vec!["a.py".to_owned()]), toolkit(&[]), files);
    let kept = focused.focused(vec![finding("a.py"), finding("b.py")]);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].file(), Some("a.py"));
}

fn skipped_of(focus: &[&str], units: &[(&str, AnalysisLanguage, String)]) -> (Vec<String>, Vec<SkippedFile>) {
    skipped_with("", focus, units)
}

/// As `skipped_of`, with the rule file `config` choosing the global `[exclude] paths` list.
fn skipped_with(config: &str, focus: &[&str], units: &[(&str, AnalysisLanguage, String)]) -> (Vec<String>, Vec<SkippedFile>) {
    let set = RuleSet::resolve(&RuleConfigFile::parse("ward-rules.toml", &format!("version = 1\n{config}")), &[], &[]);
    assert_eq!(set.problems(), Vec::<String>::new());
    let files = no_files();
    let gate = AnalysisGate::new("ward", settings(&[], &[]), &focused_on(focus), toolkit(&[]), files);
    let units = units.iter().map(|(path, language, text)| SourceUnit::new(*path, *language, text.as_str()).expect("unit")).collect();
    let (kept, skipped) = gate.without_skipped(units, &set);
    (kept.iter().map(|unit| unit.path().to_owned()).collect(), skipped)
}

fn bundle() -> String {
    (0..300).map(|i| format!("var a{i}=function(e,t){{return this.x(e,t)}};")).collect()
}

#[test]
fn minified_scripts_are_left_out_by_name_or_by_their_long_code_lines_and_listed() {
    let script = "export function add(a, b) {\n  return a + b;\n}\n".to_owned();
    let data = format!("export const PIXELS = \"{}\";\nexport function size() {{\n  return PIXELS.length;\n}}\n", "QUJD".repeat(4_000));
    let units = [
        ("lib/vendor.min.js", AnalysisLanguage::JavaScript, script.clone()),
        ("dist/app.js", AnalysisLanguage::JavaScript, bundle()),
        ("src/pixels.ts", AnalysisLanguage::TypeScript, data),
        ("src/add.ts", AnalysisLanguage::TypeScript, script),
        ("tool.py", AnalysisLanguage::Python, bundle()),
    ];
    let (kept, skipped) = skipped_of(&[], &units);
    assert_eq!(kept, ["src/pixels.ts", "src/add.ts", "tool.py"]);
    assert_eq!(skipped, [SkippedFile::minified("lib/vendor.min.js"), SkippedFile::minified("dist/app.js")]);
}

#[test]
fn the_findings_a_project_comment_suppresses_leave_the_run_unless_the_check_turns_it_off() {
    let detail = FindingDetail { rule_id: "ward:javascript/no-eval".to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
    let finding = AnalysisFinding::new(detail, Some("a.js".to_owned()), Some((2, 1))).expect("finding");
    let unit = SourceUnit::new("a.js", AnalysisLanguage::JavaScript, "// eslint-disable-next-line no-eval -- reviewed\neval(1);\n").expect("unit");
    let honoring = AnalysisSettings { honor_suppressions: true, ..settings(&[], &[]) };
    let (kept, suppressed) = honored(honoring, &finding, &unit);
    assert_eq!((kept.findings().len(), suppressed.len()), (0, 1));
    let (kept, suppressed) = honored(settings(&[], &[]), &finding, &unit);
    assert_eq!((kept.findings().len(), suppressed.len()), (1, 0));
    let listed = results::with_suppressed(GateResult::new("ward", GateStatus::Passed), &[(finding, ProjectSuppression { line: 2, rule: "no-eval".to_owned(), reason: Some("reviewed".to_owned()), directive: "eslint-disable-next-line" })]);
    assert_eq!((listed.suppressed.len(), listed.suppressed[0].reason.as_deref(), listed.suppressed[0].by.as_str()), (1, Some("reviewed"), "eslint-disable-next-line"));
}

#[test]
fn a_python_noqa_is_listed_as_suppressed_and_reported_when_the_check_turns_honoring_off() {
    let detail = FindingDetail { rule_id: "ward:python/unused-import".to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
    let finding = AnalysisFinding::new(detail, Some("a.py".to_owned()), Some((1, 8))).expect("finding");
    let unit = SourceUnit::new("a.py", AnalysisLanguage::Python, "import os  # noqa: F401\n").expect("unit");
    let honoring = AnalysisSettings { honor_suppressions: true, ..settings(&[], &[]) };
    let (kept, suppressed) = honored(honoring, &finding, &unit);
    assert_eq!((kept.findings().len(), suppressed.len(), suppressed[0].1.directive), (0, 1, "noqa"));
    let (kept, suppressed) = honored(settings(&[], &[]), &finding, &unit);
    assert_eq!((kept.findings().len(), suppressed.len()), (1, 0));
}

#[test]
fn a_script_that_opens_with_a_library_banner_is_vendored_and_one_with_its_own_header_is_not() {
    let banner = "/*! fooquery v1.2.3 | (c) Someone | MIT license */\nexport const a = 1;\n".to_owned();
    let own = "/* Copyright (c) Acme Corp. */\nexport const a = 1;\n".to_owned();
    let units = [
        ("src/lib.js", AnalysisLanguage::JavaScript, banner.clone()),
        ("src/own.js", AnalysisLanguage::JavaScript, own),
        ("src/lib.py", AnalysisLanguage::Python, banner),
    ];
    let (kept, skipped) = skipped_of(&[], &units);
    assert_eq!(kept, ["src/own.js", "src/lib.py"]);
    assert_eq!(skipped, [SkippedFile::new("src/lib.js", "vendored")]);
    assert_eq!(skipped_of(&["src/lib.js"], &units[..1]).1, Vec::new());
}

#[test]
fn vendored_files_are_left_out_in_any_language_and_listed_unless_named() {
    let units = [
        ("vendor/lib.py", AnalysisLanguage::Python, "x = 1\n".to_owned()),
        ("a/third_party/b.ts", AnalysisLanguage::TypeScript, "export const a = 1;\n".to_owned()),
        ("src/vendor.py", AnalysisLanguage::Python, "x = 1\n".to_owned()),
    ];
    let (kept, skipped) = skipped_of(&[], &units);
    assert_eq!(kept, ["src/vendor.py"]);
    assert_eq!(skipped, [SkippedFile::new("vendor/lib.py", "vendored"), SkippedFile::new("a/third_party/b.ts", "vendored")]);
    let (kept, skipped) = skipped_of(&["vendor/lib.py"], &units[..1]);
    assert_eq!((kept, skipped), (vec!["vendor/lib.py".to_owned()], Vec::new()));
}

#[test]
fn files_of_the_global_exclude_list_are_left_out_before_analysis_and_counted_as_excluded() {
    let source = |path: &'static str| (path, AnalysisLanguage::TypeScript, "export const a = 1;\n".to_owned());
    let units = [source("src/a.test.ts"), source("tests/deep/b.ts"), source("src/a.ts")];
    let config = "[exclude]\npaths = [\"**/*.test.ts\", \"tests/**\"]\n";
    let (kept, skipped) = skipped_with(config, &[], &units);
    assert_eq!(kept, ["src/a.ts"]);
    let excluded = |path: &str| SkippedFile::new(path, "excluded");
    assert_eq!(skipped, [excluded("src/a.test.ts"), excluded("tests/deep/b.ts")]);
    let counts = FileCounts { analysed: 1, from_cache: 0 };
    assert_eq!(counts.describe(&skipped), "1 file(s) analysed, 0 read from the cache, 2 skipped (2 excluded)");
    assert_eq!(skipped_with(config, &["src/a.test.ts"], &units[..1]).1, Vec::new());
}

#[test]
fn scope_production_leaves_out_the_findings_in_test_files() {
    let finding = finding_in;
    let files = no_files;
    let production = AnalysisSettings { production_only: true, ..settings(&[], &[]) };
    let all = vec![finding("src/a.py"), finding("tests/test_a.py")];
    let kept = AnalysisGate::new("ward", production, &Focus::Project, toolkit(&[]), files()).in_scope(all.clone());
    assert_eq!(kept.iter().map(|f| f.file()).collect::<Vec<_>>(), [Some("src/a.py")]);
    assert_eq!(AnalysisGate::new("ward", settings(&[], &[]), &Focus::Project, toolkit(&[]), files()).in_scope(all).len(), 2);
}

#[test]
fn a_minified_script_that_path_names_is_analysed() {
    let (kept, skipped) = skipped_of(&["dist/app.js"], &[("dist/app.js", AnalysisLanguage::JavaScript, bundle())]);
    assert_eq!((kept, skipped), (vec!["dist/app.js".to_owned()], Vec::new()));
}

fn focused_on(paths: &[&str]) -> Focus {
    focused_on_owned(&paths.iter().map(|path| (*path).to_owned()).collect::<Vec<_>>())
}

fn focused_on_owned(paths: &[String]) -> Focus {
    if paths.is_empty() { Focus::Project } else { Focus::Analyse(paths.to_vec()) }
}

fn gate_with_focus(focus: &[&str]) -> AnalysisGate {
    let files = no_files();
    AnalysisGate::new("ward", settings(&[], &[]), &focused_on(focus), toolkit(&[]), files)
}

#[test]
fn a_file_over_the_limit_that_nobody_named_is_listed_as_not_analysed() {
    let large = vec![TooLarge { path: "gen/Big.java".to_owned(), bytes: 9_000_000 }];
    let (kept, skipped, errors) = gate_with_focus(&[]).without_oversized(Vec::new(), large);
    assert_eq!(skipped, [SkippedFile::too_large("gen/Big.java", 9_000_000)]);
    assert!(kept.is_empty() && errors.is_empty());
}

#[test]
fn a_file_over_the_limit_that_path_names_is_an_analysis_error_never_a_pass() {
    let large = vec![TooLarge { path: "gen/Big.java".to_owned(), bytes: 9_000_000 }, TooLarge { path: "gen/Other.java".to_owned(), bytes: 5_000_000 }];
    let (_, skipped, errors) = gate_with_focus(&["gen/Big.java"]).without_oversized(Vec::new(), large);
    assert_eq!(skipped, [SkippedFile::too_large("gen/Other.java", 5_000_000)]);
    assert_eq!(errors, [RuleExecutionError { rule_id: None, path: Some("gen/Big.java".to_owned()), reason: "not analysed: 9000000 bytes, over the limit of 1048576 bytes".to_owned() }]);
    let status = results::result("ward", &results::with_errors(RuleRunResult::default(), errors), &[]);
    assert_eq!(status.status, GateStatus::ExecutionError);
    assert!(status.stderr.contains("gen/Big.java") && status.stderr.contains("9000000 bytes"), "{}", status.stderr);
}

#[test]
fn a_unit_over_the_limit_is_left_out_and_a_small_one_is_kept() {
    let big = format!("{}\n", "x = 1".repeat(oversize::MAX_FILE_BYTES as usize / 4));
    let units = vec![SourceUnit::new("big.py", AnalysisLanguage::Python, big.as_str()).expect("unit"), SourceUnit::new("small.py", AnalysisLanguage::Python, "x = 1\n").expect("unit")];
    let (kept, skipped, _) = gate_with_focus(&[]).without_oversized(units, Vec::new());
    assert_eq!((kept.iter().map(|unit| unit.path()).collect::<Vec<_>>(), skipped.len()), (vec!["small.py"], 1));
    assert_eq!(skipped[0].path, "big.py");
}

/// A cache that keeps its entries in memory.
#[derive(Default)]
struct Memory(std::sync::Mutex<BTreeMap<String, String>>);

impl AnalysisCache for Memory {
    fn read(&self, key: &str) -> Option<String> {
        self.0.lock().expect("lock").get(key).cloned()
    }
    fn write(&self, key: &str, value: &str) {
        self.0.lock().expect("lock").insert(key.to_owned(), value.to_owned());
    }
}

/// Parses a file into as many leaves as it has bytes, and counts the parses.
struct OnePerByte(Arc<std::sync::atomic::AtomicUsize>);

impl LanguageFrontend for OnePerByte {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let leaf = SyntaxNode::leaf("x", Span::new(1, 1, 1, 1, 0, 0).expect("span"));
        ParseResult { tree: SyntaxNode { children: vec![leaf.clone(); unit.text().len()].into(), ..leaf }, diagnostics: Vec::new() }
    }
}

fn dense_gate(focus: &[&str]) -> AnalysisGate {
    dense_gate_counting(focus, Arc::default())
}

fn dense_gate_counting(focus: &[&str], parses: Arc<std::sync::atomic::AtomicUsize>) -> AnalysisGate {
    let files = no_files();
    let mut toolkit = Rc::try_unwrap(toolkit(&[])).ok().expect("one owner");
    toolkit.frontends = vec![FrontendSupport::new(AnalysisLanguage::Python, Arc::new(OnePerByte(parses)))];
    AnalysisGate::new("ward", settings(&[], &[]), &focused_on(focus), Rc::new(toolkit), files)
}

fn two_files() -> Vec<SourceUnit> {
    let dense = "x".repeat(100);
    vec![SourceUnit::new("dense.py", AnalysisLanguage::Python, dense.as_str()).expect("unit"), SourceUnit::new("small.py", AnalysisLanguage::Python, "x = 1\n").expect("unit")]
}

const SMALL: oversize::SyntaxBudget = oversize::SyntaxBudget { measured_from_bytes: 10, max_nodes: 50 };

#[test]
fn a_file_whose_tree_is_over_the_work_limit_is_listed_as_not_analysed() {
    let (kept, skipped, errors) = dense_gate(&[]).without_complex(two_files(), SMALL, &Memory::default());
    assert_eq!(kept.iter().map(|unit| unit.path()).collect::<Vec<_>>(), ["small.py"]);
    assert_eq!(skipped, [SkippedFile::too_complex("dense.py", 50)]);
    assert!(errors.is_empty());
}

#[test]
fn a_second_run_over_the_same_files_measures_without_parsing_again() {
    let parses = Arc::new(std::sync::atomic::AtomicUsize::default());
    let gate = dense_gate_counting(&[], Arc::clone(&parses));
    let cache = Memory::default();
    let first = gate.without_complex(two_files(), SMALL, &cache);
    let after_first = parses.load(std::sync::atomic::Ordering::SeqCst);
    let second = gate.without_complex(two_files(), SMALL, &cache);
    assert_eq!(after_first, 1, "only the file over the measuring size is parsed");
    assert_eq!(parses.load(std::sync::atomic::Ordering::SeqCst), 1, "the warm run reads the count from the cache");
    assert_eq!((first.1, second.1.len()), (vec![SkippedFile::too_complex("dense.py", 50)], 1));
}

#[test]
fn a_cache_entry_tells_the_verdict_for_the_limits_it_covers() {
    assert_eq!(known_verdict("40", 50), Some(false));
    assert_eq!(known_verdict("60", 50), Some(true));
    assert_eq!(known_verdict(">50", 50), Some(true), "a file over a limit is over the same limit");
    assert_eq!(known_verdict(">50", 20), Some(true), "and over a lower one");
    assert_eq!(known_verdict(">50", 80), None, "but a higher limit has to be measured again");
    assert_eq!(known_verdict("garbage", 50), None);
}

#[test]
fn a_file_under_the_measuring_size_is_kept_without_a_parse() {
    let budget = oversize::SyntaxBudget { measured_from_bytes: 1_000, max_nodes: 0 };
    let (kept, skipped, _) = dense_gate(&[]).without_complex(two_files(), budget, &Memory::default());
    assert_eq!((kept.len(), skipped.len()), (2, 0));
}

#[test]
fn a_file_over_the_work_limit_that_path_names_is_an_analysis_error_never_a_pass() {
    let (kept, skipped, errors) = dense_gate(&["dense.py"]).without_complex(two_files(), SMALL, &Memory::default());
    assert_eq!((kept.len(), skipped.len()), (1, 0));
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].path.as_deref(), Some("dense.py"));
    assert_eq!(errors[0].reason, "not analysed: over the limit of 50 syntax nodes");
    let status = results::result("ward", &results::with_errors(RuleRunResult::default(), errors), &[]);
    assert_eq!(status.status, GateStatus::ExecutionError);
}

fn manifest_gate(manifests: Rc<Manifests>) -> GateResult {
    focused_manifest_gate(manifests, &[])
}

/// The manifest gate over `a.py`, checking after an edit of the `focus` paths when there are any.
fn focused_manifest_gate(manifests: Rc<Manifests>, focus: &[String]) -> GateResult {
    let registry = CheckRegistry::new(vec![Box::new(EachManifestProvider)]).expect("registry");
    let frontend = Arc::new(OneLeaf) as Arc<dyn LanguageFrontend>;
    let rule = RuleDefinition::new("ward:python/each", [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"each-manifest\"").expect("rule");
    let toolkit = Rc::new(RuleToolkit {
        naming_files: Vec::new(),
        engine: RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry))),
        frontends: vec![FrontendSupport::new(AnalysisLanguage::Python, frontend).with_manifests(["package.json".to_owned()])],
        catalog: vec![rule],
        catalog_errors: Vec::new(),
        faults: Default::default(),
        dependencies: Vec::new(),
        type_facts: Vec::new(),
        caches: Box::new(NoCaches),
        version: "test".to_owned(),
        targets: Box::new(NoTargets),
    });
    let units = Ok(vec![SourceUnit::new("a.py", AnalysisLanguage::Python, "x = 1\n").expect("unit")]);
    let files = (Rc::new(Sources(units)) as Rc<dyn SourceUnits>, Rc::new(Configuration(None)) as Rc<dyn RuleConfigurationFiles>);
    let gate = AnalysisGate::new("ward", settings(&[], &[]), &focused_on_owned(focus), toolkit, files).with_manifests(manifests);
    gate.execute(&Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None))
}

#[test]
fn project_rules_read_the_manifests_their_frontends_name() {
    let texts = BTreeMap::from([("package.json".to_owned(), "{}".to_owned())]);
    let manifests = Rc::new(Manifests(Ok(ProjectFiles::new(texts)), RefCell::new(Vec::new())));
    let result = manifest_gate(Rc::clone(&manifests));
    assert_eq!(manifests.1.borrow().as_slice(), [BTreeSet::from(["package.json".to_owned()])]);
    assert_eq!(result.status, GateStatus::Failed, "{result:?}");
}

#[test]
fn a_check_after_an_edit_runs_no_rule_over_the_whole_project() {
    let texts = BTreeMap::from([("package.json".to_owned(), "{}".to_owned())]);
    let manifests = Rc::new(Manifests(Ok(ProjectFiles::new(texts)), RefCell::new(Vec::new())));
    let result = focused_manifest_gate(manifests, &["a.py".to_owned()]);
    assert_eq!(result.status, GateStatus::Passed, "{result:?}");
    assert_eq!(result.project_rules_not_run, 1);
    assert_eq!(result.summary.as_deref(), Some("1 rule(s), 0 finding(s), 1 file(s) analysed, 0 read from the cache, 1 project rule(s) wait for the full check"));
}

#[test]
fn a_whole_check_and_an_edit_of_a_file_it_does_not_analyse_name_no_waiting_rule() {
    let manifests = || Rc::new(Manifests(Ok(ProjectFiles::empty()), RefCell::new(Vec::new())));
    for focus in [Vec::new(), vec!["gone.py".to_owned()]] {
        let result = focused_manifest_gate(manifests(), &focus);
        assert_eq!(result.project_rules_not_run, 0);
        assert!(!result.summary.unwrap_or_default().contains("wait for the full check"), "{focus:?}");
    }
}

#[test]
fn manifests_that_cannot_be_read_are_an_execution_error() {
    let manifests = Rc::new(Manifests(Err("cannot read package.json".to_owned()), RefCell::new(Vec::new())));
    let result = manifest_gate(manifests);
    assert_eq!((result.status, result.summary.as_deref()), (GateStatus::ExecutionError, Some("cannot read package.json")));
}

struct NoFacts;

impl TypeFacts for NoFacts {
    fn facts_in(&self, _: &SourceUnit, _: Option<&SyntaxNode>, _: &[Span], _: &BTreeSet<ward_analysis_api::domain::types::FactKind>) -> Arc<ward_analysis_api::domain::types::UnitTypeFacts> {
        Arc::default()
    }
}

#[test]
fn only_a_language_with_native_type_facts_gets_them() {
    let frontend = Arc::new(OneLeaf) as Arc<dyn LanguageFrontend>;
    let typed: Vec<LanguageTypeFacts> = vec![(AnalysisLanguage::Python, Arc::new(NoFacts))];
    assert!(with_types(&FrontendSupport::new(AnalysisLanguage::Python, Arc::clone(&frontend)), &typed).type_facts().is_some());
    assert!(with_types(&FrontendSupport::new(AnalysisLanguage::Java, frontend), &typed).type_facts().is_none());
}

#[test]
fn a_language_gets_its_type_facts_only_when_a_rule_reads_its_types() {
    let typed: Vec<LanguageTypeFacts> = vec![(AnalysisLanguage::CSharp, Arc::new(NoFacts)), (AnalysisLanguage::Python, Arc::new(NoFacts))];
    let rule = |capability, language| RuleDefinition::new(if language == AnalysisLanguage::CSharp { "ward:csharp/y" } else { "ward:python/y" }, [language], capability, AnalysisSeverity::Error, "check = \"x\"").expect("rule");
    assert!(typed_by_rules(&typed, &[rule(RuleCapability::Syntax, AnalysisLanguage::CSharp)]).is_empty());
    let asked = typed_by_rules(&typed, &[rule(RuleCapability::Types, AnalysisLanguage::CSharp), rule(RuleCapability::Syntax, AnalysisLanguage::Python)]);
    assert_eq!(asked.iter().map(|(language, _)| *language).collect::<Vec<_>>(), vec![AnalysisLanguage::CSharp]);
}

struct CountingAdapters(Arc<std::sync::atomic::AtomicUsize>, AnalysisLanguage);

impl crate::application::analysis::TypeFactsAdapters for CountingAdapters {
    fn languages(&self) -> &'static [AnalysisLanguage] {
        match self.1 {
            AnalysisLanguage::CSharp => &[AnalysisLanguage::CSharp],
            _ => &[AnalysisLanguage::Python],
        }
    }

    fn for_project(&self, _: &Path) -> Vec<LanguageTypeFacts> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        vec![(self.1, Arc::new(NoFacts))]
    }
}

/// A gate whose C# and Python adapters count how often their facts are built.
fn counting_gate(settings: AnalysisSettings) -> (AnalysisGate, Arc<std::sync::atomic::AtomicUsize>, Arc<std::sync::atomic::AtomicUsize>) {
    let (csharp_built, python_built) = (Arc::new(std::sync::atomic::AtomicUsize::new(0)), Arc::new(std::sync::atomic::AtomicUsize::new(0)));
    let toolkit = Rc::new(RuleToolkit {
        naming_files: Vec::new(),
        engine: RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(CheckRegistry::empty()))),
        frontends: Vec::<FrontendSupport>::new(),
        catalog: Vec::new(),
        catalog_errors: Vec::new(),
        faults: Default::default(),
        dependencies: Vec::new(),
        type_facts: vec![Box::new(CountingAdapters(Arc::clone(&csharp_built), AnalysisLanguage::CSharp)), Box::new(CountingAdapters(Arc::clone(&python_built), AnalysisLanguage::Python))],
        caches: Box::new(NoCaches),
        version: "test".to_owned(),
        targets: Box::new(NoTargets),
    });
    let files = (Rc::new(Sources(Ok(Vec::new()))) as Rc<dyn SourceUnits>, Rc::new(Configuration(None)) as Rc<dyn RuleConfigurationFiles>);
    (AnalysisGate::new("ward", settings, &Focus::Project, toolkit, files), csharp_built, python_built)
}

fn built_counts(csharp: &std::sync::atomic::AtomicUsize, python: &std::sync::atomic::AtomicUsize) -> (usize, usize) {
    (csharp.load(std::sync::atomic::Ordering::SeqCst), python.load(std::sync::atomic::Ordering::SeqCst))
}

fn counted_rules() -> (RuleDefinition, RuleDefinition) {
    let typed = RuleDefinition::new("ward:csharp/t", [AnalysisLanguage::CSharp], RuleCapability::Types, AnalysisSeverity::Error, "check = \"x\"").expect("rule");
    let syntax = RuleDefinition::new("ward:python/s", [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"x\"").expect("rule");
    (typed, syntax)
}

#[test]
fn the_type_facts_of_a_language_are_built_only_when_a_rule_reads_its_types() {
    let (gate, csharp_built, python_built) = counting_gate(settings(&[], &[]));
    let (typed, syntax) = counted_rules();
    assert!(gate.type_facts(Path::new("/p"), std::slice::from_ref(&syntax)).expect("facts").is_empty());
    assert_eq!(built_counts(&csharp_built, &python_built), (0, 0));
    let built = gate.type_facts(Path::new("/p"), &[typed, syntax]).expect("facts");
    assert_eq!(built.iter().map(|(language, _)| *language).collect::<Vec<_>>(), vec![AnalysisLanguage::CSharp]);
    assert_eq!(built_counts(&csharp_built, &python_built), (1, 0));
}

#[test]
fn a_java_classpath_builds_the_type_facts_of_every_language_whatever_the_rules_read() {
    let configured = AnalysisSettings { java_classpath: Some("classpath.txt".to_owned()), ..settings(&[], &[]) };
    let (gate, csharp_built, python_built) = counting_gate(configured);
    let (_, syntax) = counted_rules();
    let built = gate.type_facts(Path::new("/p"), &[syntax]).expect("facts");
    assert_eq!(built.len(), 2);
    assert_eq!(built_counts(&csharp_built, &python_built), (1, 1));
}

/// Type facts that count how often they are given a project.
struct Indexed(Arc<std::sync::atomic::AtomicUsize>);

impl TypeFacts for Indexed {
    fn facts_in(&self, _: &SourceUnit, _: Option<&SyntaxNode>, _: &[Span], _: &BTreeSet<ward_analysis_api::domain::types::FactKind>) -> Arc<ward_analysis_api::domain::types::UnitTypeFacts> {
        Arc::default()
    }

    fn for_project(&self, _: &ward_analysis_api::domain::port::ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        None
    }
}

/// How often the Java and the Kotlin facts are given the project of `files`.
fn indexes_built(files: &[(&str, AnalysisLanguage)]) -> (usize, usize) {
    let (java, kotlin) = (Arc::new(std::sync::atomic::AtomicUsize::default()), Arc::new(std::sync::atomic::AtomicUsize::default()));
    let support = |language, built: &Arc<std::sync::atomic::AtomicUsize>| FrontendSupport::new(language, Arc::new(OneLeaf)).with_type_facts(Arc::new(Indexed(Arc::clone(built))));
    let mut toolkit = Rc::try_unwrap(toolkit(&[])).ok().expect("one owner");
    toolkit.frontends = vec![support(AnalysisLanguage::Java, &java), support(AnalysisLanguage::Kotlin, &kotlin)];
    let typed = |id, language| RuleDefinition::new(id, [language], RuleCapability::Types, AnalysisSeverity::Error, "check = \"x\"").expect("rule");
    toolkit.catalog = vec![typed("ward:java/t", AnalysisLanguage::Java), typed("ward:kotlin/t", AnalysisLanguage::Kotlin)];
    let units = files.iter().map(|(path, language)| SourceUnit::new(*path, *language, "x").expect("unit")).collect();
    let sources = (Rc::new(Sources(Ok(units))) as Rc<dyn SourceUnits>, no_files().1);
    AnalysisGate::new("ward", settings(&[], &[]), &Focus::Project, Rc::new(toolkit), sources).execute(&Project::new(PathBuf::from("/p"), Language::Java, BuildTool::Maven, Framework::None));
    (java.load(std::sync::atomic::Ordering::SeqCst), kotlin.load(std::sync::atomic::Ordering::SeqCst))
}

#[test]
fn a_language_without_files_is_not_indexed() {
    assert_eq!(indexes_built(&[("A.java", AnalysisLanguage::Java)]), (1, 0));
    assert_eq!(indexes_built(&[("A.java", AnalysisLanguage::Java), ("B.kt", AnalysisLanguage::Kotlin)]), (1, 1));
}

/// Sources that read no file and fail when asked for one.
struct NoSource;

impl SourceUnits for NoSource {
    fn read(&self, _: &Path, _: &[AnalysisLanguage]) -> Result<Vec<SourceUnit>, WardError> {
        Err(WardError("the project was read".to_owned()))
    }

    fn is_source(&self, _: &Path, _: &str, _: &[AnalysisLanguage]) -> bool {
        false
    }
}

#[test]
fn a_check_after_an_edit_of_a_file_that_is_not_a_source_passes_without_reading_the_project() {
    let files = || (Rc::new(NoSource) as Rc<dyn SourceUnits>, no_files().1);
    let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
    let after = AnalysisGate::new("ward", settings(&[], &[]), &focused_on(&["README.md"]), toolkit(&[]), files()).execute(&project);
    assert_eq!((after.status, after.summary.as_deref()), (GateStatus::Passed, Some("No edited file is a source file, 0 file(s) analysed, 0 read from the cache")));
    let hook = AnalysisGate::new("ward", settings(&[], &[]), &Focus::Report(vec!["README.md".to_owned()]), toolkit(&[]), files()).execute(&project);
    assert_eq!(hook.status, GateStatus::ExecutionError, "a run of another profile reads the project");
}
