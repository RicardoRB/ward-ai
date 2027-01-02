//! #1406: the functions that never return are kept per file between runs. A run that reads the kept
//! names knows what a run without a cache knows, and parses only the files that changed.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, ControlFlowLowering, LanguageFrontend, ParseResult, ProjectContext, WorkLimit};
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::application::project_facts::StoredFacts;
use ward_lang_node::domain::flow::NodeControlFlow;
use ward_lang_node::domain::flow::project::FactEntries;

/// What the runs of a test share: the entries of the cache, and the paths that the TypeScript
/// frontend parsed since they were last taken.
#[derive(Default)]
struct World {
    entries: Mutex<BTreeMap<String, String>>,
    parses: Mutex<Vec<String>>,
}

impl World {
    fn entries(&self) -> BTreeMap<String, String> {
        self.entries.lock().expect("entries").clone()
    }

    /// The parsed paths in order, a path once for each parse.
    fn take_parses(&self) -> Vec<String> {
        let mut parses = std::mem::take(&mut *self.parses.lock().expect("parses"));
        parses.sort();
        parses
    }
}

impl AnalysisCache for World {
    fn read(&self, key: &str) -> Option<String> {
        self.entries.lock().expect("entries").get(key).cloned()
    }

    fn write(&self, key: &str, value: &str) {
        self.entries.lock().expect("entries").insert(key.to_owned(), value.to_owned());
    }
}

impl LanguageFrontend for World {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.parses.lock().expect("parses").push(unit.path().to_owned());
        TypeScriptFrontend.parse(unit)
    }
}

/// How one run is made.
struct Run<'a> {
    flow: NodeControlFlow,
    /// Where the run keeps its entries; a run without it has no cache.
    cache: Option<&'a Arc<World>>,
    threads: usize,
    others: &'a [(&'a str, &'a str)],
}

impl<'a> Run<'a> {
    fn of(release: &str, cache: Option<&'a Arc<World>>) -> Self {
        let flow = NodeControlFlow::new().with_fact_entries(Arc::new(StoredFacts::new(release)));
        Self { flow, cache, threads: 1, others: &[] }
    }

    /// The digest of the names the lowering knows, and what it parsed.
    fn analyse(&self, files: &BTreeMap<String, String>) -> (String, Vec<String>) {
        let units = files.iter().map(|(path, text)| unit(path, text)).collect();
        let others = self.others.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
        let world = self.cache.cloned().unwrap_or_default();
        let limit = Arc::new(WorkLimit::new(self.threads).expect("threads"));
        let mut project = ProjectContext::new(units, others, Arc::clone(&world) as Arc<dyn LanguageFrontend>, limit);
        if self.cache.is_some() {
            project = project.with_cache(Arc::clone(&world) as Arc<dyn AnalysisCache>);
        }
        let digest = self.flow.for_project(&project).map_or_else(|| self.flow.project_digest(), |flow| flow.project_digest());
        (digest, world.take_parses())
    }
}

fn unit(path: &str, text: &str) -> SourceUnit {
    let language = if path.ends_with(".js") { AnalysisLanguage::JavaScript } else { AnalysisLanguage::TypeScript };
    SourceUnit::new(path, language, text).expect("unit")
}

/// A project that is analysed again after edits, with the names of the runs before.
struct Project {
    files: BTreeMap<String, String>,
    world: Arc<World>,
}

impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        let mut project = Self { files: BTreeMap::new(), world: Arc::default() };
        files.iter().for_each(|(path, text)| project.write(path, text));
        project
    }

    fn write(&mut self, path: &str, text: &str) {
        self.files.insert(path.to_owned(), text.to_owned());
    }

    /// Analyses with the cache, checks that a run without one knows the same, and gives the names
    /// the run knows and what it parsed.
    fn run(&self) -> (Vec<String>, Vec<String>) {
        let (digest, parses) = Run::of("1", Some(&self.world)).analyse(&self.files);
        let (fresh, _) = Run::of("1", None).analyse(&self.files);
        assert_eq!(digest, fresh, "with and without a cache");
        (digest.split(',').filter(|name| !name.is_empty()).map(str::to_owned).collect(), parses)
    }
}

fn none() -> Vec<String> {
    Vec::new()
}

const FAIL: &str = "export function fail(message: string): never {\n  throw new Error(message);\n}\n";
const STOP: &str = "export const stop = (): never => {\n  throw new Error();\n};\n";
const PLAIN: &str = "export function add(a: number, b: number) {\n  return a + b;\n}\n";
/// The text mentions `never` and declares no such function.
const UNION: &str = "export let value: never;\n";
const BROKEN: &str = "export function fail(): never {\n  throw new Error();\n}\nexport function (\n";

fn sample() -> Project {
    Project::new(&[("fail.ts", FAIL), ("lib/stop.ts", STOP), ("plain.ts", PLAIN), ("union.ts", UNION), ("word.ts", "// never mind\n")])
}

const ALL: [&str; 2] = ["fail.fail", "lib/stop.stop"];

#[test]
fn a_cold_run_parses_each_file_that_mentions_never_once_and_an_unchanged_run_parses_none() {
    let project = sample();
    let (names, parses) = project.run();
    assert_eq!(names, ALL);
    assert_eq!(parses, ["fail.ts", "lib/stop.ts", "union.ts"]);
    assert_eq!(project.world.entries().len(), 3, "a file that declares nothing has an entry too");
    let (again, parses) = project.run();
    assert_eq!((again, parses), (names, none()));
}

#[test]
fn an_edit_parses_only_the_edited_file_that_mentions_never() {
    let mut project = sample();
    project.run();
    project.write("fail.ts", &format!("// a note\n{FAIL}"));
    assert_eq!(project.run().1, ["fail.ts"]);
    project.write("plain.ts", &format!("// a note\n{PLAIN}"));
    assert_eq!(project.run().1, none(), "a file without the return type is not read");
}

#[test]
fn a_return_type_that_is_added_or_removed_changes_the_names() {
    let mut project = sample();
    project.run();
    project.write("fail.ts", &FAIL.replace(": never", ""));
    let (names, parses) = project.run();
    assert_eq!((names, parses), (vec!["lib/stop.stop".to_owned()], none()));
    project.write("plain.ts", "export function give_up(): never {\n  throw new Error();\n}\n");
    let (names, parses) = project.run();
    assert_eq!(names, ["lib/stop.stop", "plain.give_up"]);
    assert_eq!(parses, ["plain.ts"]);
    project.write("fail.ts", FAIL);
    assert_eq!(project.run().1, none(), "the first text still has its entry");
}

#[test]
fn a_moved_file_is_known_by_its_new_module_name() {
    let mut project = sample();
    project.run();
    project.files.remove("fail.ts");
    project.write("errors/index.ts", FAIL);
    let (names, parses) = project.run();
    assert_eq!(names, ["errors.fail", "lib/stop.stop"]);
    assert_eq!(parses, ["errors/index.ts"]);
}

#[test]
fn two_files_with_one_text_and_a_ts_and_a_tsx_file_have_entries_of_their_own() {
    let project = Project::new(&[("a/fail.ts", FAIL), ("b/fail.ts", FAIL), ("c.ts", STOP), ("c.tsx", STOP)]);
    let (names, parses) = project.run();
    assert_eq!(names, ["a/fail.fail", "b/fail.fail", "c.stop"]);
    assert_eq!(parses, ["a/fail.ts", "b/fail.ts", "c.ts", "c.tsx"]);
    assert_eq!(project.world.entries().len(), 4);
    assert_eq!(project.run().1, none());
}

#[test]
fn another_release_reads_no_older_entry() {
    let project = sample();
    let (_, cold) = Run::of("1", Some(&project.world)).analyse(&project.files);
    let (_, other) = Run::of("2", Some(&project.world)).analyse(&project.files);
    assert_eq!(other, cold);
}

#[test]
fn a_file_that_does_not_parse_is_parsed_in_every_run_until_it_is_repaired() {
    let mut project = Project::new(&[("fail.ts", BROKEN)]);
    assert!(!TypeScriptFrontend.parse(&unit("fail.ts", BROKEN)).diagnostics.is_empty(), "the text does not parse");
    for _ in 0..2 {
        let (names, parses) = project.run();
        assert_eq!((names, parses), (none(), vec!["fail.ts".to_owned()]));
        assert_eq!(project.world.entries(), BTreeMap::new(), "nothing is stored");
    }
    project.write("fail.ts", FAIL);
    assert_eq!(project.run().0, ["fail.fail"]);
    assert_eq!(project.world.entries().len(), 1);
}

#[test]
fn a_truncated_or_altered_entry_is_built_again() {
    let project = Project::new(&[("fail.ts", FAIL)]);
    let (names, _) = project.run();
    let entries = project.world.entries();
    let (key, text) = entries.iter().next().expect("one entry");
    assert_eq!(entries.len(), 1);
    // The unit tests of the codec cut and alter an entry at every character.
    for broken in ["", &text[..text.len() - 1], &format!("{text}more\n")] {
        project.world.write(key, broken);
        assert_eq!(project.run(), (names.clone(), vec!["fail.ts".to_owned()]), "{broken:?}");
        assert_eq!(project.world.entries(), entries);
    }
}

#[test]
fn an_entry_holds_the_bare_names_of_its_file() {
    let project = Project::new(&[("lib/fail.ts", FAIL)]);
    project.run();
    let entries = project.world.entries();
    let text = entries.values().next().expect("one entry");
    assert_eq!(StoredFacts::new("1").decode(text), Some(BTreeSet::from(["fail".to_owned()])));
}

#[test]
fn a_javascript_file_with_a_return_type_that_the_typescript_parser_reads_is_still_known() {
    let project = Project::new(&[("fail.js", FAIL)]);
    assert_eq!(project.run().0, ["fail.fail"]);
    assert_eq!(project.run(), (vec!["fail.fail".to_owned()], none()));
}

#[test]
fn runs_without_a_cache_with_one_and_with_threads_know_the_same() {
    let mut project = sample();
    for at in 0..12 {
        project.write(&format!("many/{at}.ts"), &FAIL.replace("fail(", &format!("fail{at}(")));
    }
    let serial = Run::of("1", None).analyse(&project.files);
    let cache = Arc::default();
    for _ in 0..2 {
        let (digest, _) = Run { threads: 4, ..Run::of("1", Some(&cache)) }.analyse(&project.files);
        assert_eq!(digest, serial.0);
    }
    assert_eq!(Run { threads: 4, ..Run::of("1", None) }.analyse(&project.files), serial);
}

#[test]
fn the_javascript_lowering_reads_no_file() {
    let project = Project::new(&[("fail.ts", FAIL), ("fail.js", FAIL)]);
    let run = Run { flow: NodeControlFlow::without_project(), ..Run::of("1", Some(&project.world)) };
    assert_eq!(run.analyse(&project.files), (String::new(), none()));
    assert_eq!(project.world.entries(), BTreeMap::new());
}

#[test]
fn configuration_files_change_neither_the_names_nor_the_entries() {
    let project = sample();
    let (names, _) = project.run();
    let entries = project.world.entries();
    let others = [("tsconfig.json", "{\"compilerOptions\":{\"paths\":{\"@/*\":[\"lib/*\"]}}}"), ("package.json", "{\"name\":\"a\",\"type\":\"module\"}")];
    let run = Run { others: &others, ..Run::of("1", Some(&project.world)) };
    let (digest, parses) = run.analyse(&project.files);
    assert_eq!((digest, parses), (names.join(","), none()));
    assert_eq!(project.world.entries(), entries);
}

fn has_annotation(node: &SyntaxNode) -> bool {
    node.kind == "typeAnnotation" || node.children.iter().any(has_annotation)
}

#[test]
fn a_javascript_tree_has_no_return_type() {
    let flow_file = format!("// @flow\n{FAIL}");
    for text in [FAIL, STOP, flow_file.as_str()] {
        assert!(!has_annotation(&JavaScriptFrontend.parse(&unit("fail.js", text)).tree), "{text}");
        assert!(has_annotation(&TypeScriptFrontend.parse(&unit("fail.js", text)).tree), "{text}");
    }
}
