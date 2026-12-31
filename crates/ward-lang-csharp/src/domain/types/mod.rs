//! The type facts of C# files, read from the source of the project alone: the types it declares
//! with their namespaces, usings, partial parts, base lists and members, and the declared types
//! of the locals, parameters, fields and properties that name them, the library types of
//! `resources/types/bcl.txt`, and the calls that exactly one method answers. Every other type,
//! call and expression is unknown, and a rule that needs them reports
//! nothing.

mod assembly;
mod bcl;
mod body;
mod codec;
mod declarations;
mod expr;
mod filters;
mod consts;
mod conversions;
mod literal;
mod lookup;
mod members;
mod model;
mod read;
mod recent;
mod resolve;
mod settings;
mod typer;
mod usage;

pub use bcl::Framework;
pub use declarations::DeclarationEntries;
pub use settings::{ProjectFlag, ProjectFlags, ProjectSettings};

use declarations::{Store, Totals};
use model::Using;
use read::{Declared, FileDeclarations};
use recent::Recent;
use resolve::Index;
pub use resolve::IndexCounts;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, MoreFacts, BuildTargets, Lambdas, ProjectProperties, SpanFacts, TypeRef, UnitTypeFacts};

/// How many files are loaded before what they declare is joined, so that what a large project's
/// files declare on their own is not all held beside the joined declarations.
const LOADED_AT_ONCE: usize = 256;

type Table = Arc<HashMap<String, SpanFacts>>;

struct Project {
    index: Index,
    /// Parses a file again when its facts are asked for: the trees of a project are not kept.
    frontend: Arc<dyn LanguageFrontend>,
    /// The tables of the files asked most recently: the analysis of a file alone reads its table.
    tables: Mutex<Recent<Table>>,
}

/// The C# type facts: none until [`TypeFacts::for_project`] gives the project.
#[derive(Default)]
pub struct CSharpTypeFacts {
    settings: Vec<ProjectSettings>,
    /// The projects the build targets come from, where they are not the settings.
    builds: Option<Vec<ProjectSettings>>,
    project: Option<Project>,
    /// The assembly attributes each project lacks, by the path of the file that reports them.
    assembly: BTreeMap<String, Vec<String>>,
    /// What every file of a project has in common, by the folder of the project.
    shared: BTreeMap<String, Shared>,
    /// How what a file declares is kept in the cache of a run; none keeps nothing.
    entries: Option<Arc<dyn DeclarationEntries>>,
}

/// Whether the path names a test: a folder or a file whose name ends in `Test` or `Tests`.
fn is_test(path: &str) -> bool {
    path.split('/').map(|part| part.strip_suffix(".cs").unwrap_or(part)).any(|part| ["Test", "Tests", "test", "tests"].iter().any(|end| part.ends_with(end)))
}

/// What every file of one project has in common.
#[derive(Debug, Default)]
struct Shared {
    adds_filter: bool,
    removes_filters: bool,
    hosts: usize,
    global_usings: BTreeSet<String>,
}

impl Shared {
    fn of(implicit: &[String]) -> Self {
        Self { global_usings: implicit.iter().cloned().collect(), ..Self::default() }
    }

    fn add(&mut self, file: &FileDeclarations) {
        let said = file.antiforgery;
        self.adds_filter |= said.adds;
        self.removes_filters |= said.removes;
        self.hosts += said.hosts;
        self.global_usings.extend(file.global_usings.iter().filter_map(|using| match using {
            Using::Namespace(namespace) => Some(namespace.clone()),
            Using::Alias(..) | Using::Static(..) => None,
        }));
    }
}

impl CSharpTypeFacts {
    /// Facts that know no file yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Facts that know no file yet, for the projects `settings` describe.
    #[must_use]
    pub fn with_settings(settings: Vec<ProjectSettings>) -> Self {
        Self { settings, ..Self::default() }
    }

    /// The same facts, which take what each file is built for from `builds` in place of the
    /// settings: the rules that propose a newer form read every project of the tree, and each
    /// file that MSBuild imports around it.
    #[must_use]
    pub fn with_build_settings(mut self, builds: Vec<ProjectSettings>) -> Self {
        self.builds = Some(builds);
        self
    }

    /// The same facts, keeping what each file declares in the cache of the run as `entries` says,
    /// so that a later run parses only the files that changed.
    #[must_use]
    pub fn with_declaration_entries(mut self, entries: Arc<dyn DeclarationEntries>) -> Self {
        self.entries = Some(entries);
        self
    }

    /// The facts of the C# files among `units`, which `frontend` parses, for no known project file.
    #[must_use]
    pub fn of(units: &[SourceUnit], frontend: Arc<dyn LanguageFrontend>) -> Self {
        Self::of_with(units, frontend, Vec::new(), &WorkLimit::serial())
    }

    /// The facts of the C# files among `units`, which belong to the projects `settings` describe:
    /// each file gets the implicit usings of its project, and the library types are the ones of
    /// the lowest framework the projects target. The files are parsed on the threads of `limit`.
    #[must_use]
    pub fn of_with(units: &[SourceUnit], frontend: Arc<dyn LanguageFrontend>, settings: Vec<ProjectSettings>, limit: &WorkLimit) -> Self {
        Self::build(units, frontend, settings, limit, None)
    }

    fn build(units: &[SourceUnit], frontend: Arc<dyn LanguageFrontend>, settings: Vec<ProjectSettings>, limit: &WorkLimit, store: Option<Store<'_>>) -> Self {
        let mut declared = Declared::default();
        let mut frameworks = Vec::new();
        let mut sources = Vec::new();
        let mut shared = BTreeMap::<String, Shared>::new();
        let files: Vec<&SourceUnit> = units.iter().filter(|unit| unit.language() == AnalysisLanguage::CSharp).collect();
        let mut totals = Totals::default();
        for group in files.chunks(LOADED_AT_ONCE) {
            for (unit, found) in group.iter().zip(declarations::load(group, frontend.as_ref(), limit, store, &mut totals)) {
                let owner = settings::owner(&settings, unit.path());
                frameworks.push(owner.map(ProjectSettings::framework));
                let implicit = owner.map(ProjectSettings::implicit).unwrap_or_default();
                if let Some(owner) = owner.filter(|_| !is_test(unit.path())) {
                    shared.entry(owner.directory.clone()).or_insert_with(|| Shared::of(&implicit)).add(&found);
                }
                let attributes = declared.add(unit.path(), found, &implicit);
                sources.push(assembly::Source { path: unit.path().to_owned(), attributes });
            }
        }
        totals.log();
        declared.usage.internals_visible |= settings.iter().any(|project| project.flags.has(ProjectFlag::InternalsVisible));
        let index = Index::build(declared, settings::combined(&frameworks));
        let assembly = assembly::gaps(&sources, &settings);
        Self { settings, builds: None, project: Some(Project { index, frontend, tables: Mutex::new(Recent::default()) }), assembly, shared, entries: None }
    }

    /// Logs what the index holds. Counting the references resolves each of them, which takes long
    /// in a large project, so only a run that traces does it.
    fn log_held(&self) {
        let Some(project) = &self.project else { return };
        if log::log_enabled!(log::Level::Debug) {
            let held = project.index.sizes();
            log::debug!(
                "event=csharp-types projects={} files={} types={} library_types={} parts={} unresolved_bases={}",
                self.settings.len(),
                held.files,
                held.types,
                held.library_types,
                held.parts,
                held.unresolved_bases
            );
        }
        if log::log_enabled!(log::Level::Trace) {
            let (resolved, unresolved) = project.index.references();
            log::trace!("event=csharp-type-references resolved={resolved} unresolved={unresolved}");
        }
    }
}

impl CSharpTypeFacts {
    /// What the facts hold once they know the project: none before. The references of bodies are
    /// resolved a file at a time when its facts are asked for, so only those of declarations are
    /// counted here.
    #[must_use]
    pub fn holds(&self) -> Option<IndexCounts> {
        self.project.as_ref().map(|project| project.index.counts())
    }
}

impl Project {
    /// The table of `unit`, built from `tree` or, without one, from a parse of the unit.
    fn table(&self, unit: &SourceUnit, tree: Option<&SyntaxNode>) -> Option<Table> {
        let path = unit.path();
        if !self.index.has_file(path) {
            return None;
        }
        if let Some(known) = self.tables.lock().unwrap_or_else(PoisonError::into_inner).get(path) {
            return Some(known);
        }
        let facts = |tree: &SyntaxNode| typer::facts_of_file(&self.index, path, tree);
        let built: Table = Arc::new(tree.map_or_else(|| facts(&self.frontend.parse(unit).tree), facts));
        self.tables.lock().unwrap_or_else(PoisonError::into_inner).insert(path, Arc::clone(&built));
        Some(built)
    }
}

impl TypeFacts for CSharpTypeFacts {
    fn facts_in(&self, unit: &SourceUnit, tree: Option<&SyntaxNode>, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(table) = self.project.as_ref().and_then(|project| project.table(unit, tree)) else {
            return Arc::new(UnitTypeFacts::default());
        };
        let wanted: BTreeSet<String> = spans.iter().map(UnitTypeFacts::key).collect();
        let answers = wanted
            .into_iter()
            .filter_map(|key| {
                let known = table.get(&key)?;
                let facts = SpanFacts {
                    ty: known.ty.clone().filter(|_| kinds.contains(&FactKind::Type)),
                    shape: known.shape.clone().filter(|_| kinds.contains(&FactKind::Shape)),
                    members: known.members.clone().filter(|_| kinds.contains(&FactKind::Members)),
                    call: known.call.clone().filter(|_| kinds.contains(&FactKind::Call)),
                    constant: known.constant.clone().filter(|_| kinds.contains(&FactKind::Constant)),
                    more: MoreFacts {
                        reach: known.more.reach.filter(|_| kinds.contains(&FactKind::Members)),
                        hidden_cast: known.more.hidden_cast && kinds.contains(&FactKind::Type),
                        lambdas: if kinds.contains(&FactKind::Type) { known.more.lambdas } else { Lambdas::Run },
                        ..MoreFacts::default()
                    }
                    .into(),
                    ..SpanFacts::default()
                };
                (facts != SpanFacts::default()).then_some((key, facts))
            })
            .collect();
        Arc::new(UnitTypeFacts::new(answers))
    }

    fn answers_spans_alone(&self) -> bool {
        true
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let store = project.cache.as_deref().zip(self.entries.as_deref()).map(|(cache, entries)| Store { cache, entries });
        let mut known = Self::build(&project.units, Arc::clone(&project.frontend), self.settings.clone(), &project.limit, store);
        known.entries.clone_from(&self.entries);
        known.builds.clone_from(&self.builds);
        known.log_held();
        Some(Arc::new(known))
    }

    fn project_digest(&self) -> String {
        // What a rule reads of the project file is part of what a result depends on.
        self.project.as_ref().map(|project| format!("{}|{:?}|{:?}|{:?}|{:?}", project.index.digest(), self.settings, self.builds, self.assembly, self.shared)).unwrap_or_default()
    }

    fn project_properties(&self, unit: &SourceUnit) -> Option<ProjectProperties> {
        let mut properties = settings::owner(&self.settings, unit.path()).map(ProjectSettings::properties)?;
        properties.assembly_gaps = self.assembly.get(unit.path()).cloned().unwrap_or_default();
        if let Some(shared) = self.shared.get(&properties.directory) {
            properties.antiforgery_filter = shared.adds_filter && !shared.removes_filters && shared.hosts <= 1;
            properties.global_usings = shared.global_usings.iter().cloned().collect();
        }
        Some(properties)
    }

    fn build_targets(&self, unit: &SourceUnit) -> Option<BuildTargets> {
        let project = settings::owner(self.builds.as_deref().unwrap_or(&self.settings), unit.path())?;
        Some(BuildTargets { target_frameworks: project.target_frameworks.clone(), lang_version: project.lang_version.clone() })
    }

    fn reference_conversion(&self, from: &TypeRef, to: &TypeRef) -> Option<bool> {
        let index = &self.project.as_ref()?.index;
        index.reference_conversion(&index.typed_of(from), &index.typed_of(to))
    }
}
