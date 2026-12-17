//! The compiler's facts about a Rust project (#1248), answered from the rust-analyzer library
//! crates behind the [`TypeFacts`] port. The project is loaded once, when the first rule asks for a
//! fact, from the files Ward already read. Anything the load cannot do leaves the facts empty, so
//! the rules that need them report nothing, and the run says why.
mod layout;
mod queries;
mod surface;
mod workspace;

use crate::domain::types::RustTypeFacts;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use surface::Surfaces;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, SpanFacts, UnitTypeFacts};

/// Where the toolchain's sources of the standard library are: its sysroot and its `library`
/// folder; none when `rust-src` is not installed.
type Library = fn() -> Option<(PathBuf, PathBuf)>;

/// The facts of #681 for types and calls, and the compiler's facts for names and `Copy`.
pub struct CompilerFacts {
    base: Arc<dyn TypeFacts>,
    project: Option<Arc<Project>>,
    library: Library,
}

struct Project {
    units: Vec<SourceUnit>,
    manifests: BTreeMap<String, String>,
    limit: Arc<WorkLimit>,
    library: Library,
    toolchain: OnceLock<Option<(PathBuf, PathBuf)>>,
    session: OnceLock<Option<Mutex<workspace::Loaded>>>,
    answers: Mutex<BTreeMap<String, Arc<BTreeMap<String, SpanFacts>>>>,
    surfaces: OnceLock<Surfaces>,
}

impl CompilerFacts {
    /// Facts that know no project yet, reading the standard library from the toolchain `rustc`
    /// names.
    #[must_use]
    pub fn new() -> Self {
        Self::with_library(workspace::library_directory)
    }

    fn with_library(library: Library) -> Self {
        Self { base: Arc::new(RustTypeFacts::new()), project: None, library }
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

    /// The project loaded once, when the first file asks; none when it cannot be loaded.
    fn session(&self) -> Option<&Mutex<workspace::Loaded>> {
        self.session
            .get_or_init(|| {
                let started = std::time::Instant::now();
                let units: Vec<(&str, &str)> = self.units.iter().map(|unit| (unit.path(), unit.text())).collect();
                match workspace::load(&units, &self.manifests, self.toolchain()) {
                    Ok(loaded) => {
                        log::debug!("event=rust_facts_loaded files={} elapsed_ms={}", units.len(), started.elapsed().as_millis());
                        Some(Mutex::new(loaded))
                    }
                    Err(reason) => {
                        log::info!("event=rust_facts_unavailable reason={reason} files={}", units.len());
                        None
                    }
                }
            })
            .as_ref()
    }

    /// The facts of the file at `path`, worked out the first time it is asked.
    fn answers(&self, path: &str) -> Option<Arc<BTreeMap<String, SpanFacts>>> {
        let session = self.session()?;
        let mut known = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(answer) = known.get(path) {
            return Some(Arc::clone(answer));
        }
        let started = std::time::Instant::now();
        let loaded = session.lock().unwrap_or_else(PoisonError::into_inner);
        let texts: BTreeMap<&str, &str> = self.units.iter().map(|unit| (unit.path(), unit.text())).collect();
        let answer = Arc::new(queries::answer(&loaded, &texts, path)?);
        log::debug!("event=rust_facts_answered path={path} elapsed_ms={}", started.elapsed().as_millis());
        known.insert(path.to_owned(), Arc::clone(&answer));
        Some(answer)
    }

    fn surfaces(&self) -> &Surfaces {
        self.surfaces.get_or_init(|| {
            let started = std::time::Instant::now();
            let reads = self.limit.map(&self.units, |unit| (unit.path().to_owned(), surface::read(unit.text())));
            let toolchain = self.toolchain().map_or_else(|| "no-rust-src".to_owned(), |(sysroot, _)| sysroot.display().to_string());
            log::debug!("event=rust_facts_surfaces files={} elapsed_ms={}", reads.len(), started.elapsed().as_millis());
            Surfaces::new(reads, &self.manifests, &toolchain)
        })
    }
}

impl TypeFacts for CompilerFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        if !kinds.contains(&FactKind::Resolution) {
            return self.base.facts_of(unit, spans, kinds);
        }
        let Some(project) = &self.project else { return Arc::new(UnitTypeFacts::default()) };
        let Some(answers) = project.answers(unit.path()) else {
            log::debug!("event=rust_facts_none path={}", unit.path());
            return Arc::new(UnitTypeFacts::default());
        };
        let wanted: BTreeSet<String> = spans.iter().map(UnitTypeFacts::key).collect();
        Arc::new(UnitTypeFacts::new(answers.iter().filter(|(key, _)| wanted.contains(*key)).map(|(k, v)| (k.clone(), v.clone())).collect()))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let base = self.base.for_project(project).unwrap_or_else(|| Arc::clone(&self.base));
        let units = project.units.iter().filter(|unit| unit.language() == AnalysisLanguage::Rust).cloned().collect();
        let manifests = project.files.iter().filter(|(path, _)| path.ends_with("Cargo.toml")).map(|(path, text)| (path.clone(), text.clone())).collect();
        let project = Project {
            units,
            manifests,
            limit: Arc::clone(&project.limit),
            library: self.library,
            toolchain: OnceLock::new(),
            session: OnceLock::new(),
            answers: Mutex::new(BTreeMap::new()),
            surfaces: OnceLock::new(),
        };
        Some(Arc::new(Self { base, project: Some(Arc::new(project)), library: self.library }))
    }

    /// The declarations of #681, which every file reads of the others.
    fn project_digest(&self) -> String {
        self.base.project_digest()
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
        let context = ProjectContext { units: units.to_vec(), files: BTreeMap::new(), frontend: Arc::new(NoFrontend), limit: Arc::new(WorkLimit::serial()) };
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
    fn a_project_without_a_crate_root_has_no_facts() {
        let loose = unit("loose.rs", "use std::rc::Rc;\n");
        let facts = project_with(|| None, std::slice::from_ref(&loose));
        assert_eq!(resolved(facts.as_ref(), &loose), 0);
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
