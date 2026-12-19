//! The compiler's facts about a Rust project (#1248, #1276), answered from the rust-analyzer library
//! crates behind the [`TypeFacts`] port: what names resolve to, the type of every expression, the
//! function a call reaches and the traits a type implements. The project is loaded once, when the
//! first rule asks for a fact, from the files Ward already read. Anything the load cannot do leaves
//! the facts empty, so the rules that need them report nothing, and the run says why.
mod asm;
mod borrows;
mod code;
mod constants;
mod expression_types;
mod exports;
mod gate;
mod imports;
mod layout;
mod liveness;
mod queries;
mod stored;
mod surface;
mod typed;
mod uninhabited;
mod unsafe_ops;
mod usage;
mod workspace;
mod writers;

use ra_ap_ide_db::RootDatabase;
use ra_ap_vfs::FileId;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use surface::Surfaces;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{AnalysisCache, FileWork, ProjectContext, TypeFacts, WorkLimit, phase};
use ward_analysis_api::domain::types::{FactKind, SpanFacts, UnitTypeFacts};

/// The version of the analyzer crates that work the facts out, which is part of the key of a result.
const ANALYZER: &str = "ra_ap-0.0.370";

/// Where the toolchain's sources of the standard library are: its sysroot and its `library`
/// folder; none when `rust-src` is not installed.
type Library = fn() -> Option<(PathBuf, PathBuf)>;

/// The compiler's facts: names, types, call targets and traits.
pub struct CompilerFacts {
    project: Option<Arc<Project>>,
    library: Library,
}

struct Project {
    units: Vec<SourceUnit>,
    positions: BTreeMap<String, usize>,
    manifests: BTreeMap<String, String>,
    limit: Arc<WorkLimit>,
    work: Arc<dyn FileWork>,
    library: Library,
    toolchain: OnceLock<Option<(PathBuf, PathBuf)>>,
    session: OnceLock<Option<Session>>,
    answers: Mutex<Recent>,
    hidden: Mutex<BTreeMap<String, Arc<BTreeSet<String>>>>,
    surfaces: OnceLock<Surfaces>,
    cache: Option<Arc<dyn AnalysisCache>>,
    code: OnceLock<String>,
}

/// The facts of one part of a file, by span key.
type Answer = Arc<BTreeMap<String, SpanFacts>>;

/// How many answers are kept. The files of a run are asked for in turn by the threads of the run,
/// each file by all its rules together, so the answers of the last few files serve every rule and the
/// answer of every expression of a project (more memory than the analyzer's database) is not kept.
const KEPT_ANSWERS: usize = 48;

/// The latest answers, the oldest dropped first.
#[derive(Default)]
struct Recent {
    by_file: BTreeMap<(String, Part), Answer>,
    order: std::collections::VecDeque<(String, Part)>,
}

impl Recent {
    fn get(&self, key: &(String, Part)) -> Option<Answer> {
        self.by_file.get(key).map(Arc::clone)
    }

    fn insert(&mut self, key: (String, Part), answer: Answer) {
        if self.by_file.insert(key.clone(), answer).is_none() {
            self.order.push_back(key);
        }
        while self.order.len() > KEPT_ANSWERS {
            if let Some(oldest) = self.order.pop_front() {
                self.by_file.remove(&oldest);
            }
        }
    }
}

/// What of a file is asked: what its names resolve to, or the types and calls of its expressions.
/// Each is worked out only for the files whose rules ask for it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Resolution,
    Typed,
}

impl Part {
    const fn name(self) -> &'static str {
        match self {
            Self::Resolution => "resolution",
            Self::Typed => "typed",
        }
    }
}

/// The loaded database. Each thread asks its questions of a handle of its own, taken under the
/// lock, so the files of the project are answered at the same time.
struct Session {
    db: Mutex<RootDatabase>,
    files: BTreeMap<String, FileId>,
}

impl CompilerFacts {
    /// Facts that know no project yet, reading the standard library from the toolchain `rustc`
    /// names.
    #[must_use]
    pub fn new() -> Self {
        Self::with_library(workspace::library_directory)
    }

    fn with_library(library: Library) -> Self {
        Self { project: None, library }
    }
}

impl Default for CompilerFacts {
    fn default() -> Self {
        Self::new()
    }
}

impl Project {
    fn toolchain(&self) -> Option<&(PathBuf, PathBuf)> {
        self.toolchain.get_or_init(self.library).as_ref()
    }

    /// The project loaded once, when the first file asks, and its crates' name tables worked out
    /// (the standard library's among them) so that the time of it is one named phase of the run;
    /// none when it cannot be loaded.
    fn session(&self) -> Option<&Session> {
        self.session
            .get_or_init(|| {
                phase(self.work.as_ref(), "rules: rust compiler facts", || {
                    let started = std::time::Instant::now();
                    let units: Vec<(&str, &str)> = self.units.iter().map(|unit| (unit.path(), unit.text())).collect();
                    match workspace::load(&units, &self.manifests, self.toolchain()) {
                        Ok(loaded) => {
                            let loaded_in = started.elapsed().as_millis();
                            queries::prepare(&loaded.db);
                            log::debug!("event=rust_facts_loaded files={} loaded_ms={loaded_in} elapsed_ms={}", units.len(), started.elapsed().as_millis());
                            Some(Session { db: Mutex::new(loaded.db), files: loaded.files })
                        }
                        Err(reason) => {
                            log::info!("event=rust_facts_unavailable reason={reason} files={}", units.len());
                            None
                        }
                    }
                })
            })
            .as_ref()
    }

    /// The facts of one part of the file at `path`: those of this run, else those the cache keeps
    /// for the same inputs, else worked out (which loads the analyzer) and kept for the next run.
    fn answers(&self, path: &str, part: Part) -> Option<Answer> {
        let key = (path.to_owned(), part);
        if let Some(answer) = self.answers.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
            return Some(answer);
        }
        let unit = &self.units[*self.positions.get(path)?];
        let stored = self.cache.as_ref().map(|cache| (cache, self.stored_key(unit, part)));
        let answer = match stored.as_ref().and_then(|(cache, stored_key)| stored::decode(&cache.read(stored_key)?)) {
            Some(answer) => {
                log::debug!("event=rust_facts_cache outcome=hit path={path} part={}", part.name());
                Arc::new(answer)
            }
            None => {
                log::debug!("event=rust_facts_cache outcome=miss path={path} part={}", part.name());
                let answer = Arc::new(self.worked_out(unit, part)?);
                if let Some((cache, stored_key)) = &stored
                    && let Some(text) = stored::encode(&answer)
                {
                    cache.write(stored_key, &text);
                }
                answer
            }
        };
        self.answers.lock().unwrap_or_else(PoisonError::into_inner).insert(key, Arc::clone(&answer));
        Some(answer)
    }

    /// The facts of one part of `unit` from the analyzer.
    fn worked_out(&self, unit: &SourceUnit, part: Part) -> Option<BTreeMap<String, SpanFacts>> {
        let path = unit.path();
        let session = self.session()?;
        let started = std::time::Instant::now();
        let db = session.db.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let answer = match part {
            Part::Resolution => {
                let context = queries::Context { db: &db, files: &session.files, surfaces: self.surfaces(), hidden: &self.hidden };
                queries::answer(&context, path, unit.text())
            }
            Part::Typed => typed::answer(&db, &session.files, path, unit.text(), &|name| self.surfaces().spelling(name).any(|other| other != path), gate::msrv::of_file(&self.manifests, path)),
        };
        log::debug!("event=rust_facts_answered path={path} part={} elapsed_ms={}", part.name(), started.elapsed().as_millis());
        // A file outside every crate of the loaded project has no facts, and that is kept too.
        Some(answer.unwrap_or_default())
    }

    /// The key the facts of one part of `unit` are kept under: the facts' code, the toolchain, the
    /// file, and what it reads of the other files. The rules of the run are not in it.
    fn stored_key(&self, unit: &SourceUnit, part: Part) -> String {
        let code = self.code.get_or_init(code::version);
        let surfaces = self.surfaces();
        let parts = ["rust-facts", code, &self.toolchain_key(), unit.path(), unit.text(), &surfaces.of(unit.path()), surfaces.global(), part.name()];
        let mut framed = String::new();
        for part in parts {
            framed.push_str(&part.chars().count().to_string());
            framed.push(':');
            framed.push_str(part);
            framed.push(';');
        }
        sha256(&framed)
    }

    /// What the facts of the standard library depend on: the sysroot, the size and time of the
    /// `core` source of the toolchain (an update in place changes them) and the analyzer's version.
    /// The result of a file is cached under it, so a run on the same toolchain reads nothing of the
    /// standard library for a file whose result is cached.
    fn toolchain_key(&self) -> String {
        let Some((sysroot, library)) = self.toolchain() else { return format!("no-rust-src:{ANALYZER}") };
        let stamp = std::fs::metadata(library.join("core/src/lib.rs")).ok().map(|core| {
            let seconds = core.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map(|elapsed| elapsed.as_secs());
            format!("{}:{seconds:?}", core.len())
        });
        format!("{}:{stamp:?}:{ANALYZER}", sysroot.display())
    }

    /// The read of the declarations of `unit`: kept in the cache under the file's content and the
    /// facts' code, so a warm run parses only the files that changed.
    fn read_surface(&self, unit: &SourceUnit) -> surface::Read {
        let Some(cache) = &self.cache else { return surface::read(unit.text()) };
        let key = sha256(&format!("rust-surface;{};{}", self.code.get_or_init(code::version), unit.text()));
        if let Some(read) = cache.read(&key).and_then(|text| surface::Read::decode(&text)) {
            return read;
        }
        let read = surface::read(unit.text());
        cache.write(&key, &read.encode());
        read
    }

    fn surfaces(&self) -> &Surfaces {
        self.surfaces.get_or_init(|| {
            phase(self.work.as_ref(), "rules: rust declarations", || {
                let started = std::time::Instant::now();
                let reads = self.limit.map(&self.units, |unit| (unit.path().to_owned(), self.read_surface(unit)));
                let toolchain = self.toolchain_key();
                log::debug!("event=rust_facts_surfaces files={} elapsed_ms={}", reads.len(), started.elapsed().as_millis());
                Surfaces::new(reads, &self.manifests, &toolchain)
            })
        })
    }
}

/// Adds to `known` what `facts` hold of the kinds asked: the type, the call target and the members
/// only when they were asked for, the notes always.
fn keep_asked(known: &mut SpanFacts, facts: &SpanFacts, kinds: &BTreeSet<FactKind>) {
    if kinds.contains(&FactKind::Type) {
        known.ty.clone_from(&facts.ty);
    }
    if kinds.contains(&FactKind::Call) {
        known.call.clone_from(&facts.call);
    }
    if kinds.contains(&FactKind::Members) {
        known.members.clone_from(&facts.members);
    }
    known.annotations.clone_from(&facts.annotations);
}

impl TypeFacts for CompilerFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = &self.project else { return Arc::new(UnitTypeFacts::default()) };
        let resolution = kinds.contains(&FactKind::Resolution).then_some(Part::Resolution);
        let typed = kinds.iter().any(|kind| matches!(kind, FactKind::Type | FactKind::Call | FactKind::Members)).then_some(Part::Typed);
        let mut parts = Vec::new();
        for part in resolution.into_iter().chain(typed) {
            let Some(answers) = project.answers(unit.path(), part) else {
                log::debug!("event=rust_facts_none path={} reason=no-facts", unit.path());
                return Arc::new(UnitTypeFacts::default());
            };
            parts.push((part, answers));
        }
        let wanted: BTreeSet<String> = spans.iter().map(UnitTypeFacts::key).collect();
        let mut merged: BTreeMap<String, SpanFacts> = BTreeMap::new();
        for (part, answers) in &parts {
            for (key, facts) in answers.iter().filter(|(key, _)| wanted.contains(*key)) {
                let known = merged.entry(key.clone()).or_default();
                match part {
                    Part::Resolution => known.resolved.clone_from(&facts.resolved),
                    Part::Typed => keep_asked(known, facts, kinds),
                }
            }
        }
        Arc::new(UnitTypeFacts::new(merged))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let units: Vec<SourceUnit> = project.units.iter().filter(|unit| unit.language() == AnalysisLanguage::Rust).cloned().collect();
        let manifests = project.files.iter().filter(|(path, _)| path.ends_with("Cargo.toml")).map(|(path, text)| (path.clone(), text.clone())).collect();
        let project = Project {
            positions: units.iter().enumerate().map(|(position, unit)| (unit.path().to_owned(), position)).collect(),
            units,
            manifests,
            limit: Arc::clone(&project.limit),
            work: Arc::clone(&project.work),
            library: self.library,
            toolchain: OnceLock::new(),
            session: OnceLock::new(),
            answers: Mutex::new(Recent::default()),
            hidden: Mutex::new(BTreeMap::new()),
            surfaces: OnceLock::new(),
            cache: project.cache.clone(),
            code: OnceLock::new(),
        };
        Some(Arc::new(Self { project: Some(Arc::new(project)), library: self.library }))
    }

    /// The analyzer's load is built on a thread of its own, beside the rest of the run, which finds
    /// it done or waits for what is left. It takes no permit of the work limit: the rule workers
    /// may already hold all of them.
    fn prefetch(&self) {
        let Some(project) = &self.project else { return };
        let loading = Arc::clone(project);
        log::debug!("event=rust_facts_prefetch_started files={}", project.units.len());
        let session = std::thread::spawn(move || {
            let loaded = loading.session().is_some();
            log::debug!("event=rust_facts_prefetch_session_done loaded={loaded}");
        });
        drop(session);
    }

    /// Loads the analyzer beside the run only when a missed unit has no facts of its own in the
    /// cache: a run whose rules changed but whose files did not reads the facts it kept.
    fn prefetch_missed(&self, missed: &[&SourceUnit]) {
        let Some(project) = &self.project else { return };
        let Some(cache) = &project.cache else { return self.prefetch() };
        let kept = |unit: &&SourceUnit| [Part::Resolution, Part::Typed].iter().any(|part| cache.contains(&project.stored_key(unit, *part)));
        let lacking = missed.iter().filter(|unit| !kept(unit)).count();
        log::debug!("event=rust_facts_prefetch_decided missed={} lacking_facts={lacking}", missed.len());
        if lacking > 0 {
            self.prefetch();
        }
    }

    /// What every file reads of the declarations of the others: a digest of all of them, which a
    /// body edit leaves as it was (see [`Surfaces`]).
    fn project_digest(&self) -> String {
        self.project.as_ref().map(|project| project.surfaces().global().to_owned()).unwrap_or_default()
    }

    /// What the compiler's facts of `unit` read of the other files: see [`Surfaces`].
    fn unit_digest(&self, unit: &SourceUnit) -> String {
        match &self.project {
            Some(project) if unit.language() == AnalysisLanguage::Rust => project.surfaces().of(unit.path()),
            _ => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::types::Resolved;
    use ward_analysis_api::domain::ir::SyntaxNode;
    use ward_analysis_api::domain::port::LanguageFrontend;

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
            let asked: Vec<_> = units[1..].iter().map(|unit| scope.spawn(|| facts.facts_of(unit, &[import], &BTreeSet::from([FactKind::Resolution])).at(&import).resolved.clone())).collect();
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

    #[test]
    fn loading_the_facts_is_a_named_phase_that_runs_once_even_when_the_load_fails() {
        let lib = unit("src/lib.rs", "use std::rc::Rc;\n\npub fn run() {}\n");
        let work = Arc::new(Recorded(Mutex::new(Vec::new())));
        let context = ProjectContext::new(vec![lib.clone()], BTreeMap::new(), Arc::new(NoFrontend), Arc::new(WorkLimit::serial())).with_work(work.clone());
        let facts = CompilerFacts::with_library(|| None).for_project(&context).expect("facts of the project");
        assert_eq!(resolved(facts.as_ref(), &lib) + resolved(facts.as_ref(), &lib), 0);
        assert_eq!(*work.0.lock().unwrap_or_else(PoisonError::into_inner), ["rules: rust compiler facts"]);
    }

    #[test]
    fn prefetching_loads_the_facts_before_any_file_asks_for_them() {
        let lib = unit("src/lib.rs", "use std::rc::Rc;\n\npub fn run() {}\n");
        let work = Arc::new(Recorded(Mutex::new(Vec::new())));
        let context = ProjectContext::new(vec![lib.clone()], BTreeMap::new(), Arc::new(NoFrontend), Arc::new(WorkLimit::serial())).with_work(work.clone());
        let facts = CompilerFacts::with_library(|| None).for_project(&context).expect("facts of the project");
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

    #[derive(Default)]
    struct Kept(Mutex<BTreeMap<String, String>>);

    impl AnalysisCache for Kept {
        fn read(&self, key: &str) -> Option<String> {
            self.0.lock().unwrap_or_else(PoisonError::into_inner).get(key).cloned()
        }

        fn write(&self, key: &str, value: &str) {
            self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(key.to_owned(), value.to_owned());
        }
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
}
