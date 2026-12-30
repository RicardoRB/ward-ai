//! Project checks that read summaries: those that name one summary share it, every summary of one
//! language set is made from one parse of a file and stored in one entry, and a join gets the
//! manifests of the project.

use super::common::{MemoryCache, leaf, unit};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::AnalysisLanguage::{self, Python};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisSeverity, Certainty, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult};
use ward_analysis_engine::application::rule::{
    BuiltCheck, CheckFactory, CheckProvider, CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine,
    StageInputs,
};
use ward_analysis_engine::domain::check::{FileSummaries, ProjectCheck};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch, RuleCapability, RuleDefinition};

/// A check that reports, at each file, its own name, the summary of the file and the manifests.
struct Reads {
    name: &'static str,
    shared: Option<&'static str>,
}

impl ProjectCheck for Reads {
    fn project(&self, _trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    fn summaries(&self) -> Option<&dyn FileSummaries> {
        Some(self)
    }
}

impl FileSummaries for Reads {
    fn summarize(&self, root: &SyntaxNode) -> String {
        let kind = self.shared.unwrap_or(self.name);
        format!("{kind}:{}", root.fields.get("text").map_or("", String::as_str))
    }

    fn is_readable(&self, summary: &str) -> bool {
        summary.starts_with(&format!("{}:", self.shared.unwrap_or(self.name)))
    }

    fn shared_as(&self) -> Option<&'static str> {
        self.shared
    }

    fn join(&self, summaries: &BTreeMap<String, String>) -> Vec<ProjectMatch> {
        self.join_with_files(summaries, &ProjectFiles::empty())
    }

    fn join_with_files(&self, summaries: &BTreeMap<String, String>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let manifests: Vec<&str> = files.paths().collect();
        summaries
            .iter()
            .map(|(path, summary)| ProjectMatch {
                path: path.clone(),
                span: None,
                message: format!("{} {summary} [{}]", self.name, manifests.join(",")),
            })
            .collect()
    }
}

/// Two checks that share a summary, and one with a summary of its own.
const CHECKS: [(&str, Option<&str>); 3] = [("first", Some("facts")), ("second", Some("facts")), ("own", None)];

struct Provider;

impl CheckProvider for Provider {
    fn name(&self) -> &str {
        "SharedSummaries"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        CHECKS
            .iter()
            .map(|&(name, shared)| {
                let factory = CheckFactory::new(move |_| Ok(BuiltCheck::Project(Box::new(Reads { name, shared }))));
                (name.to_owned(), factory)
            })
            .collect()
    }
}

/// Parses a file to one token holding its text, and counts the parses.
#[derive(Default)]
struct Echo(AtomicUsize);

impl LanguageFrontend for Echo {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.0.fetch_add(1, Ordering::SeqCst);
        ParseResult { tree: leaf("NAME", unit.text(), 1, 1), diagnostics: Vec::new() }
    }
}

#[derive(Default)]
struct Project {
    echo: Arc<Echo>,
    cache: MemoryCache,
}

impl Project {
    /// The messages of all three rules over `units`, and how many files were parsed.
    fn run(&self, units: &[SourceUnit], version: &str) -> (Vec<String>, usize) {
        let supports = [FrontendSupport::new(Python, Arc::clone(&self.echo) as Arc<dyn LanguageFrontend>)];
        let inputs = StageInputs { cache: &self.cache, version, release: "1", extra: "", units, frontends: &supports };
        let rules: Vec<RuleDefinition> = CHECKS.iter().map(|(name, _)| rule(name, Python)).collect();
        let registry = CheckRegistry::new(vec![Box::new(Provider)]).expect("registry");
        let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
        let files = ProjectFiles::new(BTreeMap::from([("package.json".to_owned(), "{}".to_owned())]));
        let before = self.echo.0.load(Ordering::SeqCst);
        let (found, _) = engine.run_project_cached(&inputs, &rules, &files);
        let mut messages: Vec<String> = found.iter().map(|f: &AnalysisFinding| f.message().to_owned()).collect();
        messages.sort();
        (messages, self.echo.0.load(Ordering::SeqCst) - before)
    }
}

fn rule(name: &str, language: AnalysisLanguage) -> RuleDefinition {
    let (id, body) = (format!("ward:python/{name}"), format!("check = \"{name}\""));
    RuleDefinition::new(&id, [language], RuleCapability::Syntax, AnalysisSeverity::Warning, &body).expect("rule")
}

fn files() -> [SourceUnit; 2] {
    [unit("a.py", Python, "one"), unit("b.py", Python, "two")]
}

fn expected(second_file: &str) -> Vec<String> {
    CHECKS
        .iter()
        .flat_map(|&(name, shared)| {
            let kind = shared.unwrap_or(name);
            ["one", second_file].map(|text| format!("{name} {kind}:{text} [package.json]"))
        })
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect()
}

/// Whether `value` is an entry of summaries, not the findings of the run, which quote them.
fn is_entry(value: &str) -> bool {
    value.contains("facts:") && !value.contains("package.json")
}

#[test]
fn every_check_reads_one_parse_and_one_entry_of_each_file_and_the_manifests() {
    let project = Project::default();
    assert_eq!(project.run(&files(), "v1"), (expected("two"), 2));
    let entries = project.cache.rewrite(|value| is_entry(value).then(|| {
        assert!(value.contains("own:"), "one entry holds every summary of a file: {value}");
        value.to_owned()
    }));
    assert_eq!(entries, 2);
}

#[test]
fn an_edit_parses_only_the_edited_file() {
    let project = Project::default();
    project.run(&files(), "v1");
    let edited = [unit("a.py", Python, "one"), unit("b.py", Python, "three")];
    assert_eq!(project.run(&edited, "v1"), (expected("three"), 1));
}

#[test]
fn an_entry_that_is_cut_altered_or_holds_an_unreadable_summary_is_built_again() {
    let project = Project::default();
    project.run(&files(), "v1");
    let damages: [fn(&str) -> String; 3] = [
        |entry| entry[..entry.len() - 1].to_owned(),
        |entry| entry.replace("own:", "new:"),
        // A whole entry in which one summary of the two is not readable.
        |entry| {
            let body = entry.split_once('\n').map_or("", |(_, body)| body).replace("own:", "new:");
            format!("{}\n{body}", ward_analysis_api::application::sha256(&body))
        },
    ];
    for (round, damage) in damages.into_iter().enumerate() {
        let damaged = project.cache.rewrite(|value| is_entry(value).then(|| damage(value)));
        assert_eq!(damaged, 2, "round {round}");
        assert_eq!(project.run(&files(), &format!("damaged {round}")), (expected("two"), 2), "round {round}");
        assert_eq!(project.run(&files(), &format!("repaired {round}")), (expected("two"), 0), "round {round}");
    }
}

/// A check that is unsure about the files whose summary says so.
struct Unsure;

impl ProjectCheck for Unsure {
    fn project(&self, _trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    fn summaries(&self) -> Option<&dyn FileSummaries> {
        Some(self)
    }
}

impl FileSummaries for Unsure {
    fn summarize(&self, root: &SyntaxNode) -> String {
        root.fields.get("text").cloned().unwrap_or_default()
    }

    fn is_readable(&self, _summary: &str) -> bool {
        true
    }

    fn join(&self, summaries: &BTreeMap<String, String>) -> Vec<ProjectMatch> {
        summaries.keys().map(|path| ProjectMatch { path: path.clone(), span: None, message: "found".to_owned() }).collect()
    }

    fn join_certain(&self, summaries: &BTreeMap<String, String>, _files: &ProjectFiles) -> Vec<(ProjectMatch, Certainty)> {
        let certainty = |path: &str| if summaries[path] == "maybe" { Certainty::Low } else { Certainty::High };
        self.join(summaries).into_iter().map(|found| { let sure = certainty(&found.path); (found, sure) }).collect()
    }
}

struct UnsureProvider;

impl CheckProvider for UnsureProvider {
    fn name(&self) -> &str {
        "Unsure"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        BTreeMap::from([("unsure".to_owned(), CheckFactory::new(|_| Ok(BuiltCheck::Project(Box::new(Unsure)))))])
    }
}

#[test]
fn a_join_says_how_sure_each_match_is_and_the_stored_stage_keeps_it() {
    let (echo, cache) = (Arc::new(Echo::default()), MemoryCache::default());
    let supports = [FrontendSupport::new(Python, Arc::clone(&echo) as Arc<dyn LanguageFrontend>)];
    let units = [unit("a.py", Python, "maybe"), unit("b.py", Python, "surely")];
    let inputs = StageInputs { cache: &cache, version: "v1", release: "1", extra: "", units: &units, frontends: &supports };
    let registry = CheckRegistry::new(vec![Box::new(UnsureProvider)]).expect("registry");
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    for run in ["first", "stored"] {
        let (found, _) = engine.run_project_cached(&inputs, &[rule("unsure", Python)], &ProjectFiles::empty());
        let certainties: Vec<(Option<&str>, Certainty)> = found.iter().map(|f| (f.file(), f.certainty())).collect();
        assert_eq!(certainties, [(Some("a.py"), Certainty::Low), (Some("b.py"), Certainty::High)], "{run}");
    }
}
