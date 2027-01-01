//! The compiler's facts about a Rust project (#1248, #1276), answered from the rust-analyzer library
//! crates behind the [`TypeFacts`] port: what names resolve to, the type of every expression, the
//! function a call reaches and the traits a type implements. The project is loaded once, when the
//! first rule asks for a fact, from the files Ward already read. Anything the load cannot do leaves
//! the facts empty, so the rules that need them report nothing, and the run says why.
//!
//! This file holds the port's adapter ([`CompilerFacts`]) and the state of a project; the loaded
//! database and the work of one file are in `session.rs`, the warm cache, its key and the cached
//! read of the declarations in `cache.rs`, and the facts themselves in `queries.rs` (names) and
//! `typed.rs` (types, calls, traits). The bodies too heavy for the type inference are told by
//! `weight.rs`, decided by `decision.rs` and left out by
//! `large.rs`.
mod asm;
mod attribute_names;
mod borrows;
mod cache;
mod code;
mod constants;
mod copies;
mod decision;
mod drop_parts;
mod eviction;
mod expansion;
mod expression_types;
mod exports;
mod gate;
mod imports;
mod large;
mod layout;
mod lines;
mod liveness;
mod queries;
mod roots;
mod session;
mod stored;
mod surface;
mod targets;
mod tested;
mod together;
mod tools;
mod typed;
mod uninhabited;
mod unsafe_ops;
mod usage;
mod weight;
mod workspace;
mod writers;
mod written;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use session::Session;
use surface::Surfaces;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, FileWork, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, MoreFacts, SpanFacts, UnitTypeFacts};

/// The version of the analyzer crates that work the facts out, which is part of the key of a result.
const ANALYZER: &str = "ra_ap-0.0.370";

/// Where the toolchain's sources of the standard library are: its sysroot and its `library`
/// folder; none when `rust-src` is not installed.
type Library = fn() -> Option<(PathBuf, PathBuf)>;

/// The compiler's facts: names, types, call targets and traits.
pub struct CompilerFacts {
    project: Option<Arc<Project>>,
    library: Library,
    /// How many questions the analyzer answers between two releases of what it keeps.
    release_every: usize,
}

struct Project {
    units: Vec<SourceUnit>,
    positions: BTreeMap<String, usize>,
    manifests: BTreeMap<String, String>,
    parsed: OnceLock<gate::msrv::Parsed>,
    limit: Arc<WorkLimit>,
    work: Arc<dyn FileWork>,
    library: Library,
    release_every: usize,
    toolchain: OnceLock<Option<(PathBuf, PathBuf)>>,
    session: OnceLock<Option<Session>>,
    /// The files whose crates the load works out at once; every crate when none are named.
    wanted: OnceLock<Vec<String>>,
    /// Set once a thread of the run loads the facts ahead of the files that ask, so no other is started.
    loading: AtomicBool,
    answers: Mutex<cache::Recent>,
    flights: cache::Flights,
    hidden: Mutex<BTreeMap<String, Arc<queries::Names>>>,
    surfaces: OnceLock<Surfaces>,
    /// Which bodies are too heavy, decided before the first key.
    decided: OnceLock<decision::Decision>,
    cache: Option<Arc<dyn AnalysisCache>>,
    code: OnceLock<String>,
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

impl CompilerFacts {
    /// Facts that know no project yet, reading the standard library from the toolchain `rustc`
    /// names.
    #[must_use]
    pub fn new() -> Self {
        Self::with_library(workspace::library_directory)
    }

    fn with_library(library: Library) -> Self {
        Self { project: None, library, release_every: eviction::ANSWERS_PER_RELEASE }
    }
}

impl Default for CompilerFacts {
    fn default() -> Self {
        Self::new()
    }
}

impl Project {
    fn new(units: Vec<SourceUnit>, context: &ProjectContext, library: Library, release_every: usize) -> Self {
        let manifests = context.files.iter().filter(|(path, _)| path.ends_with("Cargo.toml")).map(|(path, text)| (path.clone(), text.clone())).collect();
        Self {
            positions: units.iter().enumerate().map(|(position, unit)| (unit.path().to_owned(), position)).collect(),
            units,
            manifests,
            parsed: OnceLock::new(),
            limit: Arc::clone(&context.limit),
            work: Arc::clone(&context.work),
            library,
            release_every,
            toolchain: OnceLock::new(),
            session: OnceLock::new(),
            wanted: OnceLock::new(),
            loading: AtomicBool::new(false),
            answers: Mutex::new(cache::Recent::default()),
            flights: cache::Flights::default(),
            hidden: Mutex::new(BTreeMap::new()),
            surfaces: OnceLock::new(),
            decided: OnceLock::new(),
            cache: context.cache.clone(),
            code: OnceLock::new(),
        }
    }

    fn toolchain(&self) -> Option<&(PathBuf, PathBuf)> {
        self.toolchain.get_or_init(self.library).as_ref()
    }

    /// Takes the load of the run for the calling thread or the one it hands it to: no other is
    /// started, and the load works out the crates of the files `lacking` at once.
    fn claim_load(&self, lacking: Vec<String>) {
        let files = lacking.len();
        if self.wanted.set(lacking).is_err() {
            log::debug!("event=rust_facts_prefetch_already_decided files={files}");
        }
        self.loading.store(true, Ordering::SeqCst);
    }

    /// Loads the analyzer on the calling thread.
    fn load_now(&self) {
        let loaded = self.session().is_some();
        log::debug!("event=rust_facts_prefetch_session_done loaded={loaded}");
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
    if kinds.contains(&FactKind::Constant) {
        known.constant.clone_from(&facts.constant);
    }
    known.annotations.clone_from(&facts.annotations);
}

/// The parts of a file the `kinds` ask for.
fn parts_asked(kinds: &BTreeSet<FactKind>) -> Vec<Part> {
    let resolution = kinds.contains(&FactKind::Resolution).then_some(Part::Resolution);
    let typed = kinds.iter().any(|kind| matches!(kind, FactKind::Type | FactKind::Call | FactKind::Members | FactKind::Constant)).then_some(Part::Typed);
    resolution.into_iter().chain(typed).collect()
}

/// The facts at the `spans`, the answers of each part merged: each span is looked up, so a call
/// costs what it asks for and not the size of the file's answers.
fn merged_facts(parts: &[(Part, cache::Answer)], spans: &[Span], kinds: &BTreeSet<FactKind>) -> BTreeMap<String, SpanFacts> {
    let mut merged: BTreeMap<String, SpanFacts> = BTreeMap::new();
    for span in spans {
        for (part, answers) in parts {
            let Some((key, facts)) = UnitTypeFacts::exact_entry(answers, span) else { continue };
            if !merged.contains_key(key) {
                merged.insert(key.clone(), SpanFacts::default());
            }
            let Some(known) = merged.get_mut(key) else { continue };
            match part {
                Part::Resolution => known.more = MoreFacts { resolved: facts.more.resolved.clone(), ..MoreFacts::default() }.into(),
                Part::Typed => keep_asked(known, facts, kinds),
            }
        }
    }
    merged
}

impl TypeFacts for CompilerFacts {
    fn facts_in(&self, unit: &SourceUnit, _: Option<&SyntaxNode>, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = &self.project else { return Arc::new(UnitTypeFacts::default()) };
        let Some(parts) = project.answers_of(unit.path(), &parts_asked(kinds)) else {
            log::debug!("event=rust_facts_none path={} reason=no-facts", unit.path());
            return Arc::new(UnitTypeFacts::default());
        };
        Arc::new(UnitTypeFacts::new(merged_facts(&parts, spans, kinds)))
    }

    fn answers_spans_alone(&self) -> bool {
        true
    }

    fn work_ahead(&self, unit: &SourceUnit, kinds: &BTreeSet<FactKind>) {
        if let Some(project) = &self.project {
            project.work_ahead(unit.path(), &parts_asked(kinds));
        }
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let units: Vec<SourceUnit> = project.units.iter().filter(|unit| unit.language() == AnalysisLanguage::Rust).cloned().collect();
        let loaded = Project::new(units, project, self.library, self.release_every);
        Some(Arc::new(Self { project: Some(Arc::new(loaded)), library: self.library, release_every: self.release_every }))
    }

    /// The analyzer's load is built on a thread of its own, beside the rest of the run, which finds
    /// it done or waits for what is left. It takes no permit of the work limit: the rule workers
    /// may already hold all of them.
    fn prefetch(&self) {
        let Some(project) = &self.project else { return };
        if project.loading.load(Ordering::SeqCst) {
            return;
        }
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
        let lacking: Vec<String> = missed.iter().filter(|unit| project.lacks_facts(cache.as_ref(), unit)).map(|unit| unit.path().to_owned()).collect();
        missed.iter().filter(|unit| project.positions.contains_key(unit.path())).for_each(|unit| cache.write(&project.missed_key(unit), "missed"));
        log::debug!("event=rust_facts_prefetch_decided missed={} lacking_facts={}", missed.len(), lacking.len());
        let any = !lacking.is_empty();
        // A load that a question starts later has only the crates that the question reaches to work out.
        if project.wanted.set(lacking).is_err() {
            log::debug!("event=rust_facts_prefetch_already_decided missed={}", missed.len());
        }
        if any {
            self.prefetch();
        }
    }

    /// Loads the analyzer for the files that no run has missed as they are and that lack facts:
    /// this run misses them. A file that a run missed and that asked for no fact does not load it.
    /// Nothing when a load of this run is already under way.
    fn load_ahead(&self, units: &[&SourceUnit]) {
        let Some(project) = &self.project else { return };
        let Some(cache) = &project.cache else { return };
        if project.loading.load(Ordering::SeqCst) {
            return;
        }
        let new = |unit: &&&SourceUnit| project.positions.contains_key(unit.path()) && !cache.contains(&project.missed_key(unit));
        let lacking: Vec<String> = units.iter().filter(new).filter(|unit| project.lacks_facts(cache.as_ref(), unit)).map(|unit| unit.path().to_owned()).collect();
        if lacking.is_empty() {
            return;
        }
        log::debug!("event=rust_facts_prefetch_started files={} lacking_facts={} ahead=true", project.units.len(), lacking.len());
        project.claim_load(lacking);
        project.load_now();
    }

    /// The load of [`Self::load_ahead`] for the files whose text no run has seen (see
    /// [`Project::seen`]), which this run therefore misses and which lack facts.
    fn load_early(&self, units: &[&SourceUnit]) -> Option<Box<dyn FnOnce() + Send>> {
        let project = self.project.as_ref()?;
        let cache = project.cache.as_ref()?;
        let new = |unit: &&&SourceUnit| project.positions.contains_key(unit.path()) && !project.seen(cache.as_ref(), unit);
        let unseen: Vec<String> = units.iter().filter(new).map(|unit| unit.path().to_owned()).collect();
        if unseen.is_empty() {
            return None;
        }
        log::debug!("event=rust_facts_prefetch_started files={} lacking_facts={} early=true", project.units.len(), unseen.len());
        project.claim_load(unseen);
        let project = Arc::clone(project);
        Some(Box::new(move || project.load_now()))
    }

    /// What every file reads of the declarations of the others: a digest of all of them, which a
    /// body edit leaves as it was (see [`Surfaces`]).
    /// Empty when the run has no Rust file: nothing then reads the facts, and reading the
    /// declarations would look up the toolchain for a project of other languages.
    fn project_digest(&self) -> String {
        self.project.as_ref().filter(|project| !project.units.is_empty()).map(|project| project.surfaces().global().to_owned()).unwrap_or_default()
    }

    /// What the compiler's facts of `unit` read of the other files: see [`Surfaces`].
    fn unit_digest(&self, unit: &SourceUnit) -> String {
        match &self.project {
            Some(project) if unit.language() == AnalysisLanguage::Rust => project.file_digest(unit.path()),
            _ => String::new(),
        }
    }
}

#[cfg(test)]
mod tests;
