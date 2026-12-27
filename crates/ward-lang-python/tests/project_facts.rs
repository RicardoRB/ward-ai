//! #1406: what the files of a project declare for each other is kept per file between runs. A run
//! that reads the kept facts finds what a run without a cache finds, and parses only the files
//! that changed and those a scan reads for the first time.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{AnalysisCache, ControlFlowLowering, LanguageFrontend, ParseResult, ProjectContext, ScopeAnalysis, WorkLimit};
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::application::project_facts::StoredFacts;
use ward_lang_python::domain::flow::PythonControlFlow;
use ward_lang_python::domain::flow::project::{Declared, FactEntries, UnitFacts};
use ward_lang_python::domain::scopes::PythonScopes;

#[derive(Default)]
struct MemoryCache(Mutex<BTreeMap<String, String>>);

impl MemoryCache {
    fn entries(&self) -> BTreeMap<String, String> {
        self.0.lock().expect("cache").clone()
    }
}

impl AnalysisCache for MemoryCache {
    fn read(&self, key: &str) -> Option<String> {
        self.0.lock().expect("cache").get(key).cloned()
    }

    fn write(&self, key: &str, value: &str) {
        self.0.lock().expect("cache").insert(key.to_owned(), value.to_owned());
    }
}

/// The Python frontend, counting the parses of each path.
#[derive(Default)]
struct Counting(Mutex<BTreeMap<String, usize>>);

impl LanguageFrontend for Counting {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        *self.0.lock().expect("parses").entry(unit.path().to_owned()).or_default() += 1;
        PythonFrontend.parse(unit)
    }
}

/// What the two analyses know of a project.
#[derive(Debug, Default, PartialEq, Eq)]
struct Known {
    flow: String,
    scopes: String,
    class_bases: BTreeMap<String, Vec<String>>,
    modules: BTreeMap<String, BTreeSet<String>>,
}

impl Known {
    fn enums_and_never(&self) -> (Vec<&str>, Vec<&str>) {
        let (enums, never) = self.flow.split_once("\nnever\n").expect("two sections");
        (enums.lines().collect(), never.lines().collect())
    }

    fn never(&self, name: &str) -> bool {
        self.enums_and_never().1.contains(&name)
    }

    fn is_enum(&self, name: &str) -> bool {
        self.enums_and_never().0.contains(&name)
    }

    fn is_exception(&self, name: &str) -> bool {
        self.class_bases.contains_key(name)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Analysis {
    Scopes,
    Flow,
}

const BOTH: [Analysis; 2] = [Analysis::Scopes, Analysis::Flow];

fn analyse(files: &BTreeMap<String, String>, cache: Option<&Arc<MemoryCache>>, release: &str, order: &[Analysis]) -> (Known, BTreeMap<String, usize>) {
    let units = files.iter().map(|(path, text)| SourceUnit::new(path.as_str(), AnalysisLanguage::Python, text.as_str()).expect("unit")).collect();
    let frontend = Arc::new(Counting::default());
    let mut project = ProjectContext::new(units, BTreeMap::new(), Arc::clone(&frontend) as Arc<dyn LanguageFrontend>, Arc::new(WorkLimit::serial()));
    if let Some(cache) = cache {
        project = project.with_cache(Arc::clone(cache) as Arc<dyn AnalysisCache>);
    }
    (know(&project, release, order), frontend.0.lock().expect("parses").clone())
}

/// What the analyses of `order` know of `project`, keeping facts as the engine `release` does.
fn know(project: &ProjectContext, release: &str, order: &[Analysis]) -> Known {
    let entries = Arc::new(StoredFacts::new(release));
    let mut known = Known::default();
    for analysis in order {
        match analysis {
            Analysis::Flow => {
                let flow = PythonControlFlow::default().with_fact_entries(entries.clone()).for_project(project).expect("flow");
                known.flow = flow.project_digest();
            }
            Analysis::Scopes => {
                let builtins = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
                let scopes = PythonScopes::new(builtins).with_fact_entries(entries.clone()).for_project(project).expect("scopes");
                known.scopes = scopes.project_digest();
                known.class_bases = scopes.project_class_bases();
                known.modules = scopes.project_modules();
            }
        }
    }
    known
}

/// A project that is analysed again after edits, with the facts of the runs before.
struct Project {
    files: BTreeMap<String, String>,
    cache: Arc<MemoryCache>,
}

impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        Self {
            files: files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect(),
            cache: Arc::default(),
        }
    }

    fn write(&mut self, path: &str, text: &str) {
        self.files.insert(path.to_owned(), text.to_owned());
    }

    fn move_file(&mut self, from: &str, to: &str) {
        let text = self.files.remove(from).expect("file");
        self.files.insert(to.to_owned(), text);
    }

    /// Analyses with the cache, checks that a run without one knows the same, and gives what the
    /// run knows and what it parsed.
    fn run(&self) -> (Known, BTreeMap<String, usize>) {
        let (known, parses) = analyse(&self.files, Some(&self.cache), "1", &BOTH);
        let (fresh, _) = analyse(&self.files, None, "1", &BOTH);
        assert_eq!(known, fresh, "with and without a cache");
        (known, parses)
    }
}

fn once(paths: &[&str]) -> BTreeMap<String, usize> {
    paths.iter().map(|path| ((*path).to_owned(), 1)).collect()
}

const ERRORS: &str = "class AppFailure(Exception):\n    pass\n";
const CHILD: &str = "from errors import AppFailure\n\n\nclass ChildFailure(AppFailure):\n    pass\n";
const HELPER: &str = "from base import Base\n\n\nclass Helper(Base):\n    pass\n";
const BASE: &str = "class Base:\n    pass\n";
const COLORS: &str = "from enum import Enum\n\n\nclass Color(Enum):\n    RED = 1\n";
const STOP: &str = "from typing import NoReturn\n\n\ndef stop() -> NoReturn:\n    raise SystemExit(1)\n";
const FIRST: &str = "from stop import stop\n";
const SECOND: &str = "from first import stop\n";
const THIRD: &str = "from second import stop\n";
const PLAIN: &str = "def add(a, b):\n    return a + b\n";

fn sample() -> Project {
    Project::new(&[
        ("errors.py", ERRORS),
        ("child.py", CHILD),
        ("helper.py", HELPER),
        ("base.py", BASE),
        ("colors.py", COLORS),
        ("stop.py", STOP),
        ("first.py", FIRST),
        ("second.py", SECOND),
        ("third.py", THIRD),
        ("plain.py", PLAIN),
    ])
}

#[test]
fn a_cold_run_parses_each_file_a_scan_reads_once_and_an_unchanged_run_parses_none() {
    let project = sample();
    let (known, parses) = project.run();
    assert_eq!(parses, once(&["child.py", "colors.py", "errors.py", "first.py", "second.py", "stop.py", "third.py"]));
    assert!(known.is_exception("errors.AppFailure") && known.is_exception("child.ChildFailure"));
    assert!(known.is_enum("colors.Color"));
    assert!(["stop.stop", "first.stop", "second.stop", "third.stop"].iter().all(|name| known.never(name)));
    let (again, parses) = project.run();
    assert_eq!(again, known);
    assert_eq!(parses, BTreeMap::new());
}

#[test]
fn an_edit_of_a_file_a_scan_reads_parses_only_that_file() {
    let mut project = sample();
    let (base, _) = project.run();
    for (what, path, text) in [
        ("body", "stop.py", STOP.replace("SystemExit(1)", "SystemExit(2)")),
        ("comment", "errors.py", format!("# a note\n{ERRORS}")),
        ("renamed function", "stop.py", STOP.replace("def stop", "def halt")),
    ] {
        project.write(path, &text);
        let (known, parses) = project.run();
        assert_eq!(parses, once(&[path]), "{what}");
        assert_eq!(known.class_bases, base.class_bases, "{what}");
    }
    let (known, _) = project.run();
    assert!(known.never("stop.halt") && !known.never("third.stop"), "{known:?}");
}

#[test]
fn a_new_base_of_another_file_parses_the_file_and_those_newly_read() {
    let mut project = sample();
    let (base, _) = project.run();
    assert!(!base.is_exception("helper.Helper"));
    project.write("base.py", "class Base(Exception):\n    pass\n");
    let (known, parses) = project.run();
    assert_eq!(parses, once(&["base.py", "helper.py"]));
    assert!(known.is_exception("base.Base") && known.is_exception("helper.Helper"));
    project.write("base.py", BASE);
    let (known, _) = project.run();
    assert_eq!(known, base);
}

#[test]
fn a_renamed_exception_class_parses_the_file_and_those_newly_read() {
    let mut project = sample();
    project.write("edge.py", "from errors import Broken\n\n\nclass Edge(Broken):\n    pass\n");
    let (base, _) = project.run();
    assert!(!base.is_exception("edge.Edge"));
    project.write("errors.py", "class Broken(Exception):\n    pass\n");
    let (known, parses) = project.run();
    assert_eq!(parses, once(&["edge.py", "errors.py"]));
    assert!(known.is_exception("edge.Edge") && !known.is_exception("errors.AppFailure"), "{known:?}");
}

#[test]
fn enums_exception_classes_and_never_returning_functions_come_and_go() {
    let mut project = sample();
    let (base, _) = project.run();

    project.write("plain.py", "from enum import IntEnum\nfrom typing import Never\n\n\nclass Size(IntEnum):\n    S = 1\n\n\nclass SizeError(ValueError):\n    pass\n\n\ndef give_up() -> Never:\n    raise SizeError\n");
    let (added, _) = project.run();
    assert!(added.is_enum("plain.Size") && added.is_exception("plain.SizeError") && added.never("plain.give_up"), "{added:?}");

    project.write("colors.py", &format!("{COLORS}    GREEN = 2\n"));
    let (member, parses) = project.run();
    assert_eq!((member, parses), (added, once(&["colors.py"])));

    project.write("plain.py", PLAIN);
    let (removed, _) = project.run();
    assert_eq!(removed, base);

    project.write("stop.py", &STOP.replace(" -> NoReturn", ""));
    let (plain, _) = project.run();
    assert!(!plain.never("stop.stop") && !plain.never("third.stop"), "{plain:?}");
    project.write("stop.py", STOP);
    assert_eq!(project.run().0, base);
}

#[test]
fn a_chain_of_re_exports_broken_in_the_middle_and_restored() {
    let mut project = sample();
    let (base, _) = project.run();
    project.write("first.py", "def stop():\n    pass\n");
    let (broken, _) = project.run();
    assert!(broken.never("stop.stop") && !broken.never("second.stop") && !broken.never("third.stop"), "{broken:?}");
    project.write("first.py", FIRST);
    assert_eq!(project.run().0, base);
}

#[test]
fn a_moved_module_is_known_by_its_new_name() {
    let mut project = sample();
    let (base, _) = project.run();
    project.move_file("errors.py", "pkg/errors.py");
    project.write("child.py", &CHILD.replace("from errors", "from pkg.errors"));
    let (moved, parses) = project.run();
    assert!(moved.is_exception("pkg.errors.AppFailure") && moved.modules["pkg"].contains("errors"), "{moved:?}");
    assert_eq!(moved.class_bases["child.ChildFailure"], ["pkg.errors.AppFailure"]);
    assert_eq!(parses, once(&["child.py", "pkg/errors.py"]));
    project.move_file("pkg/errors.py", "errors.py");
    project.write("child.py", CHILD);
    assert_eq!(project.run().0, base);
}

#[test]
fn a_file_that_does_not_parse_is_parsed_in_every_run_until_it_is_repaired() {
    let mut project = sample();
    let (base, _) = project.run();
    project.write("errors.py", "class AppFailure(Exception):\n    def (\n");
    let (broken, parses) = project.run();
    assert!(!broken.is_exception("errors.AppFailure"), "{broken:?}");
    assert_eq!(parses, once(&["errors.py"]));
    assert_eq!(project.run().1, once(&["errors.py"]), "it is not remembered");
    project.write("errors.py", ERRORS);
    assert_eq!(project.run().0, base);
}

#[test]
fn neither_analysis_loses_what_the_other_stored_in_either_order() {
    let project = sample();
    for order in [[Analysis::Scopes, Analysis::Flow], [Analysis::Flow, Analysis::Scopes]] {
        let cache = Arc::default();
        let run = |order: &[Analysis]| analyse(&project.files, Some(&cache), "1", order);
        let (first, _) = run(&order[..1]);
        let (second, _) = run(&order[1..]);
        let (both, parses) = run(&order);
        assert_eq!(parses, BTreeMap::new());
        let fresh = |order: &[Analysis]| analyse(&project.files, None, "1", order).0;
        assert_eq!(first, fresh(&order[..1]));
        assert_eq!(second, fresh(&order[1..]));
        assert_eq!(both, fresh(&order));
    }
}

#[test]
fn another_release_reads_no_older_entry() {
    let project = sample();
    let (_, cold) = analyse(&project.files, Some(&project.cache), "1", &BOTH);
    let (_, other) = analyse(&project.files, Some(&project.cache), "2", &BOTH);
    assert_eq!(other, cold);
}

#[test]
fn two_files_with_one_text_and_a_relative_import_have_entries_of_their_own() {
    let user = "from .stop import stop\n";
    let plain = STOP.replace(" -> NoReturn", "");
    let project = Project::new(&[("x/stop.py", STOP), ("x/use.py", user), ("y/stop.py", &plain), ("y/use.py", user)]);
    let (known, _) = project.run();
    assert!(known.never("x.use.stop") && !known.never("y.use.stop"), "{known:?}");
    assert_eq!(project.run().1, BTreeMap::new());
}

#[test]
fn a_truncated_or_altered_entry_is_built_again() {
    let project = Project::new(&[("errors.py", ERRORS)]);
    let (known, _) = project.run();
    let entries = project.cache.entries();
    let (key, text) = entries.iter().next().expect("one entry");
    assert_eq!(entries.len(), 1);
    for at in 0..text.len() {
        let altered = format!("{}~{}", &text[..at], &text[at + 1..]);
        for broken in [&text[..at], altered.as_str()] {
            project.cache.write(key, broken);
            let (again, parses) = analyse(&project.files, Some(&project.cache), "1", &BOTH);
            assert_eq!((again, parses), (analyse(&project.files, None, "1", &BOTH).0, once(&["errors.py"])), "at {at}");
            assert_eq!(project.cache.entries(), entries);
        }
    }
    assert!(known.is_exception("errors.AppFailure"));
}

/// A cache that misses the first read of each key and holds its entry after that, as one that
/// another process writes to while an analysis runs.
#[derive(Default)]
struct WrittenMeanwhile {
    held: MemoryCache,
    missed: Mutex<BTreeSet<String>>,
}

impl AnalysisCache for WrittenMeanwhile {
    fn read(&self, key: &str) -> Option<String> {
        if self.missed.lock().expect("missed").insert(key.to_owned()) {
            return None;
        }
        self.held.read(key)
    }

    fn write(&self, key: &str, value: &str) {
        self.held.write(key, value);
    }
}

#[test]
fn facts_without_declarations_never_replace_those_another_process_wrote_meanwhile() {
    let project = Project::new(&[("colors.py", COLORS)]);
    let (_, parses) = analyse(&project.files, Some(&project.cache), "1", &[Analysis::Flow]);
    assert_eq!(parses, once(&["colors.py"]));
    let richer = project.cache.entries();
    let meanwhile = Arc::new(WrittenMeanwhile::default());
    richer.iter().for_each(|(key, text)| meanwhile.held.write(key, text));
    let unit = SourceUnit::new("colors.py", AnalysisLanguage::Python, COLORS).expect("unit");
    let context = ProjectContext::new(vec![unit], BTreeMap::new(), Arc::new(PythonFrontend), Arc::new(WorkLimit::serial())).with_cache(Arc::clone(&meanwhile) as Arc<dyn AnalysisCache>);
    // The scopes read no enum class, so they hold only the words of the file.
    know(&context, "1", &[Analysis::Scopes]);
    assert_eq!(meanwhile.held.entries(), richer);
}

fn python_files(dir: &Path, root: &Path, units: &mut Vec<SourceUnit>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).expect("directory").flatten().map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            python_files(&path, root, units);
        } else if path.extension().is_some_and(|extension| extension == "py") {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let name = path.strip_prefix(root).expect("below root").to_string_lossy().replace('\\', "/");
            units.push(SourceUnit::new(name, AnalysisLanguage::Python, text).expect("unit"));
        }
    }
}

/// The files whose stored facts differ from those built now, and how.
fn differences(units: &[SourceUnit], cache: &MemoryCache) -> BTreeMap<String, &'static str> {
    let entries = StoredFacts::new("1");
    let mut differing = BTreeMap::new();
    for unit in units {
        let parsed = PythonFrontend.parse(unit);
        let fresh = UnitFacts {
            declared: parsed.diagnostics.is_empty().then(|| Declared::of(unit, &parsed.tree)),
            ..UnitFacts::of_text(unit.text())
        };
        if entries.decode(&entries.encode(&fresh)).as_ref() != Some(&fresh) {
            differing.insert(unit.path().to_owned(), "encoding");
        }
        match cache.read(&entries.key(unit.path(), unit.text())).and_then(|text| entries.decode(&text)) {
            None => differing.insert(unit.path().to_owned(), "no entry"),
            Some(stored) if stored.words != fresh.words => differing.insert(unit.path().to_owned(), "words"),
            Some(stored) if stored.declared.is_some() && stored.declared != fresh.declared => differing.insert(unit.path().to_owned(), "declared"),
            Some(_) => None,
        };
    }
    differing
}

#[test]
fn the_stored_facts_of_the_corpora_are_the_fresh_ones() {
    if std::env::var_os("WARD_CORPUS_PYTHON").is_none() {
        return;
    }
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/corpus/out");
    for folder in ["python/healthchecks-5.0.3", "flask/CTFd-3.8.9", "python/flask-3.1.3", "python/httpx-0.29.0", "python/full-stack-fastapi-template-0.12.0"] {
        let root = corpus.join(folder);
        let mut units = Vec::new();
        python_files(&root, &root, &mut units);
        let cache = Arc::new(MemoryCache::default());
        let plain = ProjectContext::new(units.clone(), BTreeMap::new(), Arc::new(PythonFrontend), Arc::new(WorkLimit::serial()));
        let cached = plain.clone().with_cache(Arc::clone(&cache) as Arc<dyn AnalysisCache>);
        let fresh = know(&plain, "1", &BOTH);
        assert_eq!(know(&cached, "1", &BOTH), fresh, "{folder}: cold run");
        assert_eq!(know(&cached, "1", &BOTH), fresh, "{folder}: warm run");
        assert_eq!(differences(&units, &cache), BTreeMap::new(), "{folder}");
        eprintln!("{folder}: {} files compared", units.len());
    }
}
