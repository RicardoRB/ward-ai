//! One project of the Rust corpus, run as `ward check` runs a project: unit paths relative to its
//! root, its own manifests, its own linked files and the compiler's facts of `rust_support`.
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, FindingDetail, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, DependencyResolver, DependencySupport, FileSummarizer, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, SpanFacts};
use ward_analysis_engine::application::rule::{CheckRegistry, FrontendSupport};
use ward_analysis_engine::domain::rule::{RuleDefinition, RuleRunResult};
use ward_lang_rust::application::checks::rust_providers;
use ward_lang_rust::domain::dependency::{RustCrate, RustDependencyResolver, RustFileSummarizer, RustProjectLayout};

use crate::common::engine;

/// The files of one project, by paths relative to its root.
pub struct CorpusProject {
    pub units: Vec<SourceUnit>,
    /// The text of every `Cargo.toml` of the project by its path.
    pub manifests: BTreeMap<String, String>,
}

/// A package of a project whose files have no compiler facts, so its typed rules report nothing: it has no
/// crate root, or (as a crate of re-exports only) no expression whose type the facts know.
#[derive(Debug, PartialEq, Eq)]
pub struct WithoutFacts {
    /// The directory of its manifest, empty for the root package.
    pub directory: String,
    pub name: String,
    pub reason: &'static str,
    pub files: usize,
}

/// What one project gave.
pub struct ProjectRun {
    pub result: RuleRunResult,
    pub edges: usize,
    /// The files that no frontend could parse.
    pub not_analysed: usize,
    pub files_with_facts: usize,
    pub without_facts: Vec<WithoutFacts>,
    /// The time of the facts and the rules.
    pub seconds: f64,
}

/// The facts kept in memory, as `ward check` keeps them in its cache, so that asking which files
/// have facts after the run works none of them out again.
#[derive(Default)]
struct MemoryCache(Mutex<HashMap<String, String>>);

impl AnalysisCache for MemoryCache {
    fn read(&self, key: &str) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get(key).cloned()
    }

    fn write(&self, key: &str, value: &str) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(key.to_owned(), value.to_owned());
    }
}

impl CorpusProject {
    /// Every `.rs` file that is not generated and every manifest below `root`.
    pub fn read(root: &Path) -> Self {
        let mut project = Self { units: Vec::new(), manifests: BTreeMap::new() };
        project.read_folder(root, root);
        project.units.sort_by(|a, b| a.path().cmp(b.path()));
        project
    }

    fn read_folder(&mut self, root: &Path, folder: &Path) {
        for entry in fs::read_dir(folder).expect("folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                self.read_folder(root, &path);
                continue;
            }
            let relative = path.strip_prefix(root).expect("below the corpus").to_string_lossy().replace('\\', "/");
            if path.file_name().is_some_and(|name| name == "Cargo.toml") {
                self.manifests.insert(relative, fs::read_to_string(&path).expect("utf-8 manifest"));
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = fs::read_to_string(&path).expect("utf-8 source");
                if !ward_analysis_engine::domain::check::is_generated_source(&relative, &text) {
                    self.units.push(SourceUnit::new(relative, AnalysisLanguage::Rust, text).expect("a unit"));
                }
            }
        }
    }

    /// The directory and name of every manifest with a `[package]`.
    fn packages(&self) -> Vec<(String, String)> {
        self.manifests
            .iter()
            .filter_map(|(path, text)| {
                let table: toml::Table = text.parse().ok()?;
                let name = table.get("package")?.get("name")?.as_str()?.to_owned();
                Some((path.strip_suffix("Cargo.toml")?.trim_end_matches('/').to_owned(), name))
            })
            .collect()
    }

    /// The Rust dependency support over the packages, with `src` as the source directory of each,
    /// and the number of files it links.
    fn linking(&self, frontend: &FrontendSupport) -> (DependencySupport, usize) {
        let crates = self
            .packages()
            .into_iter()
            .map(|(directory, name)| RustCrate { name: name.replace('-', "_"), source_directory: below(&directory, "src") })
            .collect();
        let layout = RustProjectLayout::new(crates);
        let summaries: Vec<_> = self.units.iter().map(|unit| RustFileSummarizer.summarize(unit, &frontend.frontend().parse(unit).tree)).collect();
        let edges = RustDependencyResolver::new(layout.clone()).resolve(&summaries).len();
        let support = DependencySupport { language: AnalysisLanguage::Rust, summarizer: Arc::new(RustFileSummarizer), resolver: Arc::new(RustDependencyResolver::new(layout)) };
        (support, edges)
    }

    /// Runs `rules` over the project with the facts and on the threads of the machine.
    pub fn run(&self, rules: &[RuleDefinition]) -> ProjectRun {
        let (engine, frontends) = engine(CheckRegistry::new(rust_providers()).expect("registry"));
        let limit = Arc::new(std::thread::available_parallelism().ok().and_then(|threads| WorkLimit::new(threads.get())).unwrap_or_else(WorkLimit::serial));
        let (dependencies, edges) = self.linking(&frontends[0]);
        let started = Instant::now();
        let support = frontends[0].clone().with_cache(Arc::new(MemoryCache::default())).for_units(&self.units, &self.manifests, &limit);
        let result = engine.with_work_limit(limit).with_dependencies(vec![dependencies]).run(&self.units, std::slice::from_ref(&support), rules);
        let seconds = started.elapsed().as_secs_f64();
        let with_facts: Vec<bool> = self.units.iter().map(|unit| has_facts(&support, unit)).collect();
        ProjectRun {
            result,
            edges,
            not_analysed: self.units.iter().filter(|unit| support.parse(unit).is_none()).count(),
            files_with_facts: with_facts.iter().filter(|found| **found).count(),
            without_facts: self.without_facts(&with_facts),
            seconds,
        }
    }

    /// The packages none of whose files have facts (`with_facts` holds one entry for each unit).
    /// A file belongs to the package of the deepest directory above it. When no package at all has
    /// facts, the standard library sources are missing and the run would measure nothing typed.
    fn without_facts(&self, with_facts: &[bool]) -> Vec<WithoutFacts> {
        let packages = self.packages();
        let mut files: Vec<Vec<usize>> = vec![Vec::new(); packages.len()];
        for (position, unit) in self.units.iter().enumerate() {
            let owner = (0..packages.len()).filter(|at| is_below(unit.path(), &packages[*at].0)).max_by_key(|at| packages[*at].0.len());
            if let Some(owner) = owner {
                files[owner].push(position);
            }
        }
        let lacking: Vec<WithoutFacts> = packages
            .iter()
            .zip(&files)
            .filter(|(_, files)| !files.iter().any(|position| with_facts[*position]))
            .map(|((directory, name), files)| {
                let rooted = ["src/lib.rs", "src/main.rs"].iter().any(|root| self.units.iter().any(|unit| unit.path() == below(directory, root)));
                let reason = if rooted { "no expression of its files has a known type" } else { "no src/lib.rs or src/main.rs" };
                WithoutFacts { directory: directory.clone(), name: name.clone(), reason, files: files.len() }
            })
            .collect();
        assert!(
            lacking.len() < packages.len(),
            "no crate of the project has compiler facts: install the standard library sources with `rustup component add rust-src` (a component of rust-toolchain.toml)"
        );
        lacking
    }
}

/// `path` below `directory`, the empty directory being the root.
fn below(directory: &str, path: &str) -> String {
    if directory.is_empty() { path.to_owned() } else { format!("{directory}/{path}") }
}

fn is_below(path: &str, directory: &str) -> bool {
    directory.is_empty() || path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/'))
}

fn spans(node: &SyntaxNode, found: &mut Vec<Span>) {
    found.push(node.span);
    node.children.iter().for_each(|child| spans(child, found));
}

/// Whether the facts know the type or the call of any node of `unit`; a file outside every crate
/// has neither.
fn has_facts(support: &FrontendSupport, unit: &SourceUnit) -> bool {
    let (Some(facts), Some(parsed)) = (support.type_facts(), support.parse(unit)) else { return false };
    let mut asked = Vec::new();
    spans(&parsed.tree, &mut asked);
    let known = facts.facts_of(unit, &asked, &[FactKind::Type, FactKind::Call, FactKind::Members].into());
    asked.iter().any(|span| *known.at(span) != SpanFacts::default())
}

/// `finding` with `folder/` before its file; only what the corpus reports and labels read is kept.
pub fn in_folder(finding: &AnalysisFinding, folder: &str) -> AnalysisFinding {
    let detail = FindingDetail { rule_id: finding.rule_id().to_owned(), severity: finding.severity(), message: finding.message().to_owned() };
    let file = finding.file().map(|file| format!("{folder}/{file}"));
    let position = finding.line().map(|line| (line, finding.column().unwrap_or(1)));
    AnalysisFinding::new(detail, file, position).expect("the position of a finding").with_certainty(finding.certainty())
}
