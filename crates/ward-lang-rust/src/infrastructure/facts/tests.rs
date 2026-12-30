use super::*;
use kept::Kept;
use std::sync::PoisonError;
use ward_analysis_api::domain::types::Resolved;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::port::LanguageFrontend;

#[path = "../../../tests/support/kept.rs"]
pub(super) mod kept;

struct NoFrontend;

impl LanguageFrontend for NoFrontend {
    fn parse(&self, _: &SourceUnit) -> ward_analysis_api::domain::port::ParseResult {
        ward_analysis_api::domain::port::ParseResult { tree: SyntaxNode::leaf("x", Span::new(1, 1, 1, 1, 0, 0).expect("span")), diagnostics: Vec::new() }
    }
}

fn unit(path: &str, text: &str) -> SourceUnit {
    SourceUnit::new(path, AnalysisLanguage::Rust, text).expect("unit")
}

fn project_with(library: Library, units: &[SourceUnit]) -> Arc<dyn TypeFacts> {
    let context = ProjectContext::new(units.to_vec(), BTreeMap::new(), Arc::new(NoFrontend), Arc::new(WorkLimit::serial()));
    CompilerFacts::with_library(library).for_project(&context).expect("facts of the project")
}

fn resolved(facts: &dyn TypeFacts, unit: &SourceUnit) -> usize {
    let whole = Span::new(1, 1, 3, 1, 0, unit.text().len()).expect("span");
    let answer = facts.facts_of(unit, &[whole], &BTreeSet::from([FactKind::Resolution]));
    usize::from(!answer.is_empty())
}

#[test]
fn without_rust_src_the_facts_are_empty() {
    let lib = unit("src/lib.rs", "use std::rc::Rc;\n\npub fn run() {}\n");
    let facts = project_with(|| None, std::slice::from_ref(&lib));
    assert_eq!(resolved(facts.as_ref(), &lib), 0);
}

#[test]
fn without_rust_src_no_type_or_call_is_given() {
    let lib = unit("src/lib.rs", "pub fn run(v: Vec<u8>) -> usize {\n    v.len()\n}\n");
    let facts = project_with(|| None, std::slice::from_ref(&lib));
    let whole = Span::new(1, 1, 3, 1, 0, lib.text().len()).expect("span");
    let kinds = BTreeSet::from([FactKind::Type, FactKind::Call, FactKind::Members]);
    assert!(facts.facts_of(&lib, &[whole], &kinds).is_empty());
}

#[test]
fn a_project_without_a_crate_root_has_no_facts() {
    let loose = unit("loose.rs", "use std::rc::Rc;\n");
    let facts = project_with(|| None, std::slice::from_ref(&loose));
    assert_eq!(resolved(facts.as_ref(), &loose), 0);
}

/// The files of a project are answered by several threads at once, each from a handle of its own.
#[test]
fn several_threads_ask_for_the_facts_of_different_files_at_once() {
    let text = "use std::rc::Rc;\n\npub fn run() {}\n";
    let mut units = vec![unit("src/lib.rs", "mod a;\nmod b;\nmod c;\nmod d;\n")];
    units.extend(["a", "b", "c", "d"].map(|name| unit(&format!("src/{name}.rs"), text)));
    let manifests = BTreeMap::from([("Cargo.toml".to_owned(), "[package]\nname = \"x\"\nedition = \"2021\"\n".to_owned())]);
    let context = ProjectContext::new(units.clone(), manifests, Arc::new(NoFrontend), Arc::new(WorkLimit::serial()));
    let facts = CompilerFacts::new().for_project(&context).expect("facts of the project");
    let import = Span::from_byte_range(text, 4..15).expect("span");
    let answers: Vec<Vec<Resolved>> = std::thread::scope(|scope| {
        let asked: Vec<_> = units[1..].iter().map(|unit| scope.spawn(|| facts.facts_of(unit, &[import], &BTreeSet::from([FactKind::Resolution])).at(&import).more.resolved.clone())).collect();
        asked.into_iter().map(|thread| thread.join().expect("answer")).collect()
    });
    let expected: Vec<Resolved> = if workspace::library_directory().is_some() { vec![Resolved::UnusedImport] } else { Vec::new() };
    assert_eq!(answers, vec![expected; 4]);
}

#[test]
fn the_key_of_a_file_follows_the_toolchain() {
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    let key = |library: Library| project_with(library, std::slice::from_ref(&lib)).unit_digest(&lib);
    let one = key(|| Some((PathBuf::from("/toolchains/one"), PathBuf::from("/toolchains/one/library"))));
    assert_eq!(one, key(|| Some((PathBuf::from("/toolchains/one"), PathBuf::from("/toolchains/one/library")))));
    assert_ne!(one, key(|| Some((PathBuf::from("/toolchains/two"), PathBuf::from("/toolchains/two/library")))));
    assert_ne!(one, key(|| None));
}

struct Recorded(Mutex<Vec<String>>);

impl FileWork for Recorded {
    fn run(&self, _: &str, _: ward_analysis_api::domain::port::FilePhase, _: &str, work: &mut dyn FnMut()) {
        work();
    }

    fn phase(&self, name: &str, _: std::time::Instant) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push(name.to_owned());
    }
}

/// A one-file project whose fact load reports its phase to the returned recorder.
fn recorded_project() -> (SourceUnit, Arc<Recorded>, Arc<dyn TypeFacts>) {
    let lib = unit("src/lib.rs", "use std::rc::Rc;\n\npub fn run() {}\n");
    let work = Arc::new(Recorded(Mutex::new(Vec::new())));
    let context = ProjectContext::new(vec![lib.clone()], BTreeMap::new(), Arc::new(NoFrontend), Arc::new(WorkLimit::serial())).with_work(work.clone());
    let facts = CompilerFacts::with_library(|| None).for_project(&context).expect("facts of the project");
    (lib, work, facts)
}

#[test]
fn loading_the_facts_is_a_named_phase_that_runs_once_even_when_the_load_fails() {
    let (lib, work, facts) = recorded_project();
    assert_eq!(resolved(facts.as_ref(), &lib) + resolved(facts.as_ref(), &lib), 0);
    assert_eq!(*work.0.lock().unwrap_or_else(PoisonError::into_inner), ["rules: rust compiler facts"]);
}

#[test]
fn prefetching_loads_the_facts_before_any_file_asks_for_them() {
    let (lib, work, facts) = recorded_project();
    assert!(work.0.lock().unwrap_or_else(PoisonError::into_inner).is_empty(), "nothing loads before the run knows a file is analysed");
    facts.prefetch();
    let started = std::time::Instant::now();
    while !work.0.lock().unwrap_or_else(PoisonError::into_inner).iter().any(|name| name == "rules: rust compiler facts") {
        assert!(started.elapsed().as_secs() < 30, "the load never ran");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(resolved(facts.as_ref(), &lib), 0);
    assert_eq!(work.0.lock().unwrap_or_else(PoisonError::into_inner).iter().filter(|name| *name == "rules: rust compiler facts").count(), 1);
}

#[test]
fn a_warm_run_reads_the_declarations_of_unchanged_files_from_the_cache() {
    let (lib, other) = (unit("src/lib.rs", "pub fn run() {}\n"), unit("src/other.rs", "pub fn size() -> u8 {\n    1\n}\n"));
    let cache = Arc::new(Kept::default());
    let digests = |units: &[SourceUnit]| {
        let context = ProjectContext::new(units.to_vec(), BTreeMap::new(), Arc::new(NoFrontend), Arc::new(WorkLimit::serial())).with_cache(cache.clone());
        let facts = CompilerFacts::with_library(|| None).for_project(&context).expect("facts of the project");
        (facts.unit_digest(&units[0]), facts.project_digest())
    };
    let cold = digests(&[lib.clone(), other.clone()]);
    let kept = cache.0.lock().unwrap_or_else(PoisonError::into_inner).len();
    assert_eq!(kept, 2, "each file's declarations are kept once");
    assert_eq!(digests(&[lib.clone(), other.clone()]), cold);
    assert_eq!(cache.0.lock().unwrap_or_else(PoisonError::into_inner).len(), kept, "a warm run parses and writes nothing");
    let edited = unit("src/other.rs", "pub fn size() -> u16 {\n    1\n}\n");
    assert_ne!(digests(&[lib, edited]).1, cold.1);
    assert_eq!(cache.0.lock().unwrap_or_else(PoisonError::into_inner).len(), kept + 1, "only the edited file is read again");
}

#[test]
fn the_key_of_a_file_is_empty_for_another_language_and_without_a_project() {
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    assert_eq!(CompilerFacts::new().unit_digest(&lib), "");
    let facts = project_with(|| None, std::slice::from_ref(&lib));
    assert_ne!(facts.unit_digest(&lib), "");
    assert_eq!(facts.unit_digest(&SourceUnit::new("a.py", AnalysisLanguage::Python, "x = 1\n").expect("unit")), "");
}

#[test]
fn a_project_without_rust_files_has_no_digest_and_reads_no_declarations() {
    let cache = Arc::new(Kept::default());
    let python = SourceUnit::new("a.py", AnalysisLanguage::Python, "x = 1\n").expect("unit");
    let context = ProjectContext::new(vec![python], BTreeMap::new(), Arc::new(NoFrontend), Arc::new(WorkLimit::serial())).with_cache(cache.clone());
    let facts = CompilerFacts::with_library(|| None).for_project(&context).expect("facts of the project");
    assert_eq!(facts.project_digest(), "");
    assert!(cache.0.lock().unwrap_or_else(PoisonError::into_inner).is_empty());
}

/// The length of a sha-256 digest written in hex.
const SHA256_HEX_DIGITS: usize = 64;

fn toolchain_one() -> Option<(PathBuf, PathBuf)> {
    Some((PathBuf::from("/toolchains/one"), PathBuf::from("/toolchains/one/library")))
}

fn toolchain_two() -> Option<(PathBuf, PathBuf)> {
    Some((PathBuf::from("/toolchains/two"), PathBuf::from("/toolchains/two/library")))
}

fn project_of(library: Library, unit: &SourceUnit) -> Project {
    let context = ProjectContext::new(vec![unit.clone()], BTreeMap::new(), Arc::new(NoFrontend), Arc::new(WorkLimit::serial()));
    Project::new(vec![unit.clone()], &context, library, eviction::ANSWERS_PER_RELEASE)
}

fn stored_key_of(library: Library, unit: &SourceUnit, part: Part) -> String {
    project_of(library, unit).stored_key(unit, part)
}

#[test]
fn the_stored_key_of_a_part_is_a_digest_that_follows_each_input() {
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    let key = stored_key_of(toolchain_one, &lib, Part::Typed);
    assert_eq!(key.len(), SHA256_HEX_DIGITS, "a sha-256 digest in hex");
    assert!(key.chars().all(|digit| digit.is_ascii_hexdigit()));
    assert_eq!(key, stored_key_of(toolchain_one, &lib, Part::Typed), "the same inputs, the same key");
    assert_ne!(key, stored_key_of(toolchain_one, &lib, Part::Resolution), "the part");
    assert_ne!(key, stored_key_of(toolchain_two, &lib, Part::Typed), "the toolchain");
    assert_ne!(key, stored_key_of(|| None, &lib, Part::Typed), "no toolchain");
    assert_ne!(key, stored_key_of(toolchain_one, &unit("src/lib.rs", "pub fn walk() {}\n"), Part::Typed), "the text");
    assert_ne!(key, stored_key_of(toolchain_one, &unit("src/other.rs", "pub fn run() {}\n"), Part::Typed), "the path");
}

#[test]
fn the_parts_of_a_stored_key_are_framed_so_that_a_move_between_two_of_them_changes_it() {
    let moved = |path: &str, text: &str| stored_key_of(toolchain_one, &unit(path, text), Part::Typed);
    assert_ne!(moved("src/ab.rs", "c"), moved("src/ab.r", "sc"));
    assert_ne!(moved("a", "bc"), moved("ab", "c"));
}

#[test]
fn without_rust_src_the_toolchain_key_names_only_the_analyzer() {
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    assert_eq!(project_of(|| None, &lib).toolchain_key(), format!("no-rust-src:{ANALYZER}"));
}

fn scratch_toolchain() -> Option<(PathBuf, PathBuf)> {
    let sysroot = std::env::temp_dir().join("ward-rust-facts-toolchain-key");
    let library = sysroot.join("library");
    Some((sysroot, library))
}

#[test]
fn the_toolchain_key_follows_the_size_of_the_core_source_of_the_toolchain() {
    let (sysroot, library) = scratch_toolchain().expect("toolchain");
    let core = library.join("core/src");
    std::fs::create_dir_all(&core).expect("folder");
    std::fs::write(core.join("lib.rs"), "abc").expect("core");
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    let project = project_of(scratch_toolchain, &lib);
    let small = project.toolchain_key();
    assert!(small.starts_with(&sysroot.display().to_string()), "the sysroot: {small}");
    assert!(small.contains("Some(\"3:Some("), "the size and the time of the core source: {small}");
    assert!(small.ends_with(&format!(":{ANALYZER}")), "the analyzer: {small}");
    assert_eq!(small, project.toolchain_key(), "nothing changed");
    std::fs::write(core.join("lib.rs"), "abcde").expect("core");
    let larger = project.toolchain_key();
    assert_ne!(small, larger);
    assert!(larger.contains("Some(\"5:Some("), "{larger}");
    std::fs::remove_file(core.join("lib.rs")).expect("remove");
    let missing = project.toolchain_key();
    assert!(missing.contains(":None:"), "no core source, no stamp: {missing}");
    std::fs::remove_dir_all(&sysroot).expect("clean");
}

fn typed_answer(facts: &dyn TypeFacts, unit: &SourceUnit) -> Arc<UnitTypeFacts> {
    let whole = Span::from_byte_range(unit.text(), unit.text().find("v.len").expect("call")..unit.text().find("()\n").expect("call") + 2).expect("span");
    facts.facts_of(unit, &[whole], &BTreeSet::from([FactKind::Type, FactKind::Call]))
}

/// A crate of two files, its facts on a limit of `threads` permits.
fn lengths(threads: usize) -> (Vec<SourceUnit>, Arc<Kept>, Arc<WorkLimit>, Arc<dyn TypeFacts>) {
    let text = "pub fn run(v: Vec<u8>) -> usize {\n    v.len()\n}\n";
    let units = vec![unit("src/lib.rs", "mod a;\n"), unit("src/a.rs", text)];
    let manifests = BTreeMap::from([("Cargo.toml".to_owned(), "[package]\nname = \"x\"\nedition = \"2021\"\n".to_owned())]);
    let cache = Arc::new(Kept::default());
    let limit = Arc::new(WorkLimit::new(threads).expect("limit"));
    let context = ProjectContext::new(units.clone(), manifests, Arc::new(NoFrontend), limit.clone()).with_cache(cache.clone());
    let facts = CompilerFacts::new().for_project(&context).expect("facts of the project");
    (units, cache, limit, facts)
}

#[test]
fn the_facts_of_a_file_asked_before_during_and_after_the_load_are_the_same() {
    for threads in [1, 2, 4] {
        let (units, _, _, alone) = lengths(threads);
        let expected = typed_answer(alone.as_ref(), &units[1]);
        assert_eq!(expected.is_empty(), workspace::library_directory().is_none());
        let (units, cache, limit, facts) = lengths(threads);
        facts.project_digest();
        let declarations = cache.0.lock().unwrap_or_else(PoisonError::into_inner).len();
        facts.prefetch();
        let asked: Vec<usize> = (0..8).collect();
        let during = limit.map(&asked, |_| typed_answer(facts.as_ref(), &units[1]));
        assert!(during.iter().all(|answer| *answer == expected), "{threads} threads");
        assert_eq!(typed_answer(facts.as_ref(), &units[1]), expected);
        let kept = cache.0.lock().unwrap_or_else(PoisonError::into_inner).len() - declarations;
        assert_eq!(kept, usize::from(!expected.is_empty()), "the answer of the file is worked out and kept once");
    }
}

/// A one-file project that loads on two threads over `cache`, reporting its phases to `work`.
fn kept_project(lib: &SourceUnit, cache: &Arc<Kept>, work: &Arc<Recorded>) -> Arc<dyn TypeFacts> {
    let limit = Arc::new(WorkLimit::new(2).expect("limit"));
    let context = ProjectContext::new(vec![lib.clone()], BTreeMap::new(), Arc::new(NoFrontend), limit).with_work(work.clone()).with_cache(cache.clone());
    CompilerFacts::with_library(|| None).for_project(&context).expect("facts of the project")
}

#[test]
fn only_a_file_that_no_run_has_missed_loads_the_facts_ahead() {
    let cache = Arc::new(Kept::default());
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    let loads = |lib: &SourceUnit, ask: &dyn Fn(&dyn TypeFacts)| {
        let work = Arc::new(Recorded(Mutex::new(Vec::new())));
        ask(kept_project(lib, &cache, &work).as_ref());
        work.0.lock().unwrap_or_else(PoisonError::into_inner).iter().filter(|name| *name == "rules: rust compiler facts").count()
    };
    assert_eq!(loads(&lib, &|facts| facts.load_ahead(&[&lib])), 1, "no run has seen it");
    let work = Arc::new(Recorded(Mutex::new(Vec::new())));
    let missing = kept_project(&lib, &cache, &work);
    missing.load_ahead(&[&lib]);
    missing.prefetch_missed(&[&lib]);
    assert_eq!(loads(&lib, &|facts| facts.load_ahead(&[&lib])), 0, "a run missed it, and it asked for no fact");
    let edited = unit("src/lib.rs", "pub fn run() { }\n");
    assert_eq!(loads(&edited, &|facts| facts.load_ahead(&[&edited])), 1, "an edit is new");
}

/// The facts of every part of every file of a small project, with a release after every `every`
/// answers.
fn all_facts_releasing_every(every: usize) -> Vec<(String, Part, BTreeMap<String, SpanFacts>)> {
    let units = [
        unit("src/lib.rs", "mod a;\nmod b;\nuse std::rc::Rc;\n\nmacro_rules! twice {\n    ($e:expr) => {\n        ($e, $e)\n    };\n}\n\npub fn run(v: Vec<u8>) -> (usize, usize) {\n    twice!(v.len())\n}\n"),
        unit("src/a.rs", "use std::collections::HashMap;\n\nfn unused() {}\n\npub fn size(map: &HashMap<u8, String>) -> usize {\n    let one = 1u8.clone();\n    map.get(&one).map_or(0, String::len)\n}\n"),
        unit("src/b.rs", "pub fn name(text: &str) -> String {\n    format!(\"{}\", text.to_owned())\n}\n"),
        unit("tests/t.rs", "#[test]\nfn runs() {\n    assert_eq!(x::run(vec![1]), (1, 1));\n}\n"),
    ];
    let manifests = BTreeMap::from([("Cargo.toml".to_owned(), "[package]\nname = \"x\"\nedition = \"2021\"\n".to_owned())]);
    let context = ProjectContext::new(units.to_vec(), manifests, Arc::new(NoFrontend), Arc::new(WorkLimit::serial()));
    let project = Project::new(units.to_vec(), &context, workspace::library_directory, every);
    units
        .iter()
        .flat_map(|unit| [Part::Resolution, Part::Typed].map(|part| (unit.path().to_owned(), part)))
        .map(|(path, part)| {
            let answer = project.answers(&path, part).map(|answer| (*answer).clone()).unwrap_or_default();
            (path, part, answer)
        })
        .collect()
}

#[test]
fn the_facts_are_the_same_whenever_the_analyzer_releases_what_it_keeps() {
    let never = all_facts_releasing_every(0);
    assert_eq!(never.iter().any(|(_, _, answer)| !answer.is_empty()), workspace::library_directory().is_some());
    for every in [1, eviction::ANSWERS_PER_RELEASE] {
        assert!(all_facts_releasing_every(every) == never, "release after every {every}");
    }
}

/// Runs the early load the facts give for `units`, and says whether they gave one.
fn loaded_early(facts: &dyn TypeFacts, units: &[&SourceUnit]) -> bool {
    let load = facts.load_early(units);
    let given = load.is_some();
    if let Some(load) = load {
        load();
    }
    given
}

fn loads_of(work: &Recorded) -> usize {
    work.0.lock().unwrap_or_else(PoisonError::into_inner).iter().filter(|name| *name == "rules: rust compiler facts").count()
}

/// Facts over `cache` and their recorder, for one run.
fn run_over(cache: &Arc<Kept>, lib: &SourceUnit) -> (Arc<dyn TypeFacts>, Arc<Recorded>) {
    let work = Arc::new(Recorded(Mutex::new(Vec::new())));
    (kept_project(lib, cache, &work), work)
}

/// What a run does with its one file, in the order it does it, after the decision to load early.
fn finishes(facts: &dyn TypeFacts, lib: &SourceUnit) {
    facts.project_digest();
    facts.load_ahead(&[lib]);
    facts.prefetch_missed(&[lib]);
    facts.work_ahead(lib, &BTreeSet::from([FactKind::Resolution, FactKind::Type]));
    resolved(facts, lib);
}

#[test]
fn a_new_text_starts_one_load_early_and_nothing_starts_another() {
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    let (facts, work) = run_over(&Arc::new(Kept::default()), &lib);
    assert!(loaded_early(facts.as_ref(), &[&lib]));
    finishes(facts.as_ref(), &lib);
    assert_eq!(loads_of(&work), 1);
}

#[test]
fn an_early_load_starts_only_where_the_decision_after_the_declarations_loads_too() {
    let cache = Arc::new(Kept::default());
    let first = unit("src/lib.rs", "pub fn run() {}\n");
    let second = unit("src/lib.rs", "pub fn run() { }\n");
    for lib in [&first, &second] {
        let (facts, work) = run_over(&cache, lib);
        assert!(loaded_early(facts.as_ref(), &[lib]), "a new text");
        finishes(facts.as_ref(), lib);
        assert_eq!(loads_of(&work), 1);
    }
    for (lib, what) in [(&second, "the same text again"), (&first, "an undo to an older text")] {
        let (facts, work) = run_over(&cache, lib);
        assert!(!loaded_early(facts.as_ref(), &[lib]), "{what}");
        facts.load_ahead(&[lib]);
        assert_eq!(loads_of(&work), 0, "{what}: today's decision loads nothing either");
    }
    let elsewhere = unit("src/other.rs", "pub fn run() {}\n");
    let (facts, _) = run_over(&cache, &elsewhere);
    assert!(!loaded_early(facts.as_ref(), &[&elsewhere]), "a text seen at another path is left to the later decision");
}

#[test]
fn a_run_killed_after_the_declarations_leaves_the_load_to_the_later_decision() {
    let cache = Arc::new(Kept::default());
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    run_over(&cache, &lib).0.project_digest();
    let (facts, work) = run_over(&cache, &lib);
    assert!(!loaded_early(facts.as_ref(), &[&lib]));
    facts.load_ahead(&[&lib]);
    assert_eq!(loads_of(&work), 1, "no run has missed it");
}

/// A cache that notes the keys in the order they are written.
#[derive(Default)]
struct Ordered(Kept, Mutex<Vec<String>>);

impl AnalysisCache for Ordered {
    fn read(&self, key: &str) -> Option<String> {
        self.0.read(key)
    }

    fn write(&self, key: &str, value: &str) {
        self.1.lock().unwrap_or_else(PoisonError::into_inner).push(key.to_owned());
        self.0.write(key, value);
    }
}

/// The proof the early load rests on: nothing about a text is written before the reads of the
/// declarations, whatever a run asks first.
#[test]
fn the_declarations_of_every_file_are_written_before_any_other_entry_of_a_run() {
    let units = [unit("src/lib.rs", "mod a;\nuse std::rc::Rc;\n"), unit("src/a.rs", "pub fn size() {}\n")];
    let manifests = BTreeMap::from([("Cargo.toml".to_owned(), "[package]\nname = \"x\"\nedition = \"2021\"\n".to_owned())]);
    let asks: [fn(&dyn TypeFacts, &SourceUnit); 4] = [
        |facts, lib| facts.load_ahead(&[lib]),
        |facts, lib| facts.prefetch_missed(&[lib]),
        |facts, lib| {
            resolved(facts, lib);
        },
        |facts, lib| facts.work_ahead(lib, &BTreeSet::from([FactKind::Type])),
    ];
    for (at, ask) in asks.iter().enumerate() {
        let cache = Arc::new(Ordered::default());
        let context = ProjectContext::new(units.to_vec(), manifests.clone(), Arc::new(NoFrontend), Arc::new(WorkLimit::serial())).with_cache(cache.clone());
        let facts = CompilerFacts::new().for_project(&context).expect("facts of the project");
        ask(facts.as_ref(), &units[0]);
        facts.project_digest();
        let surfaces: BTreeSet<String> = units.iter().map(sha256_of_surface).collect();
        let written = cache.1.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let first: BTreeSet<String> = written.iter().take(units.len()).cloned().collect();
        assert_eq!(first, surfaces, "ask {at}: {written:?}");
    }
}

fn sha256_of_surface(unit: &SourceUnit) -> String {
    ward_analysis_api::application::sha256(&format!("rust-surface;{};{}", code::version(), unit.text()))
}

#[test]
fn a_cache_that_takes_nothing_leaves_every_run_to_load_as_a_first_one() {
    struct Refuses;
    impl AnalysisCache for Refuses {
        fn read(&self, _: &str) -> Option<String> {
            None
        }

        fn write(&self, _: &str, _: &str) {}
    }
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    for _ in 0..2 {
        let work = Arc::new(Recorded(Mutex::new(Vec::new())));
        let limit = Arc::new(WorkLimit::new(2).expect("limit"));
        let context = ProjectContext::new(vec![lib.clone()], BTreeMap::new(), Arc::new(NoFrontend), limit).with_work(work.clone()).with_cache(Arc::new(Refuses));
        let facts = CompilerFacts::with_library(|| None).for_project(&context).expect("facts of the project");
        assert!(loaded_early(facts.as_ref(), &[&lib]));
        finishes(facts.as_ref(), &lib);
        assert_eq!(loads_of(&work), 1);
    }
}

#[test]
fn no_early_load_without_a_cache_or_for_a_file_that_is_not_of_the_project() {
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    let without_cache = project_with(|| None, std::slice::from_ref(&lib));
    assert!(!loaded_early(without_cache.as_ref(), &[&lib]), "no cache");
    let (facts, _) = run_over(&Arc::new(Kept::default()), &lib);
    let other = unit("src/gone.rs", "pub fn gone() {}\n");
    assert!(!loaded_early(facts.as_ref(), &[&other]), "not a file of the project");
    assert!(!loaded_early(&CompilerFacts::new(), &[&lib]), "no project");
}

/// A cache that panics on every read while `failing`, so that working out an answer panics.
#[derive(Default)]
struct Failing {
    kept: Kept,
    failing: std::sync::atomic::AtomicBool,
}

impl AnalysisCache for Failing {
    fn read(&self, key: &str) -> Option<String> {
        assert!(!self.failing.load(std::sync::atomic::Ordering::SeqCst), "the answer stops");
        self.kept.read(key)
    }

    fn write(&self, key: &str, value: &str) {
        self.kept.write(key, value);
    }
}

#[test]
fn an_ask_after_an_answer_that_panicked_ahead_works_it_out_again_and_keeps_nothing() {
    let cache = Arc::new(Failing::default());
    let lib = unit("src/lib.rs", "pub fn run() {}\n");
    let limit = Arc::new(WorkLimit::new(2).expect("limit"));
    let context = ProjectContext::new(vec![lib.clone()], BTreeMap::new(), Arc::new(NoFrontend), limit).with_cache(cache.clone());
    let facts = CompilerFacts::with_library(|| None).for_project(&context).expect("facts of the project");
    assert!(loaded_early(facts.as_ref(), &[&lib]));
    facts.project_digest();
    let kept = || cache.kept.0.lock().unwrap_or_else(PoisonError::into_inner).len();
    let before = kept();
    cache.failing.store(true, std::sync::atomic::Ordering::SeqCst);
    let kinds = BTreeSet::from([FactKind::Resolution]);
    let ahead = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| facts.work_ahead(&lib, &kinds)));
    assert!(ahead.is_err(), "the answer ahead panics");
    for _ in 0..2 {
        let asked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| resolved(facts.as_ref(), &lib)));
        assert!(asked.is_err(), "an ask works it out again and never gives no facts");
    }
    assert_eq!(kept(), before, "nothing is kept of a failed answer");
}
