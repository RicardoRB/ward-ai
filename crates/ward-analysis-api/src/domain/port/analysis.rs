//! The ports of the analysis: parse, summarize, resolve and look up.

use crate::domain::ir::{
    AnalysisFinding, AnalysisLanguage, ControlFlowGraph, DependencyEdge, ExpressionTypes,
    FileSummary, SourceUnit, Span, SyntaxNode,
};
use crate::domain::scope::UnitScopes;
use crate::domain::types::{FactKind, BuildTargets, ProjectProperties, SpanFacts, TypeRef, UnitTypeFacts};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A key-value store that keeps analysis results between runs.
pub trait AnalysisCache: Send + Sync {
    /// The value stored under `key`.
    fn read(&self, key: &str) -> Option<String>;

    /// Stores `value` under `key`.
    fn write(&self, key: &str, value: &str);

    /// Whether a value is stored under `key`, without reading it when the cache can tell.
    fn contains(&self, key: &str) -> bool {
        self.read(key).is_some()
    }

    /// Called once when a run is done with the cache; a cache that grows keeps itself within its limit here.
    fn finish(&self) {}

    /// Called in place of [`Self::finish`] by a run that analysed only edited files, which is on
    /// the path of every edit: a cache may put off work whose cost grows with what it holds.
    fn finish_after_edit(&self) {
        self.finish();
    }
}

/// The builtin names of a language for each environment.
pub trait BuiltinNames: Send + Sync {
    /// The names of `environments`.
    fn of(&self, environments: &BTreeSet<String>) -> BTreeSet<String>;
}

impl<F: Fn(&BTreeSet<String>) -> BTreeSet<String> + Send + Sync> BuiltinNames for F {
    fn of(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
        self(environments)
    }
}

/// The tree and the diagnostics of one parsed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseResult {
    /// The syntax tree, also when the file has errors.
    pub tree: SyntaxNode,
    /// The syntax problems found.
    pub diagnostics: Vec<AnalysisFinding>,
}

/// The syntax nodes of a file, counted up to a limit (#1250).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeCount {
    /// The file has this many nodes, no more than the limit.
    Within(u64),
    /// The file has more nodes than the limit.
    Over,
}

/// Parses the files of one language.
pub trait LanguageFrontend: Send + Sync {
    /// The tree and diagnostics of `unit`.
    fn parse(&self, unit: &SourceUnit) -> ParseResult;

    /// The syntax nodes of `unit` when it has at most `max_nodes`, else [`NodeCount::Over`]. A
    /// frontend whose builder counts nodes stops building at the limit and frees what it built;
    /// this default parses the whole file.
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        let nodes = self.parse(unit).tree.node_count();
        if nodes > max_nodes { NodeCount::Over } else { NodeCount::Within(nodes) }
    }
}

/// The files of a project and the frontend that parses them.
#[derive(Clone)]
pub struct ProjectContext {
    /// The source files.
    pub units: Vec<SourceUnit>,
    /// The other files of the project, by path.
    pub files: BTreeMap<String, String>,
    /// The frontend of the language.
    pub frontend: Arc<dyn LanguageFrontend>,
    /// The threads that per-file work of the project, such as parsing every file, may use.
    pub limit: Arc<super::WorkLimit>,
    /// Where the project work that no file owns is timed, such as loading the compiler's facts.
    pub work: Arc<dyn super::FileWork>,
    /// The cache of the run, where facts that cost work to compute may be kept between runs.
    pub cache: Option<Arc<dyn AnalysisCache>>,
}

impl ProjectContext {
    /// A project whose shared work is not timed.
    #[must_use]
    pub fn new(units: Vec<SourceUnit>, files: BTreeMap<String, String>, frontend: Arc<dyn LanguageFrontend>, limit: Arc<super::WorkLimit>) -> Self {
        Self { units, files, frontend, limit, work: Arc::new(super::UntimedFileWork), cache: None }
    }

    /// The same project, timing its shared work in `work`.
    #[must_use]
    pub fn with_work(mut self, work: Arc<dyn super::FileWork>) -> Self {
        self.work = work;
        self
    }

    /// The same project, keeping what costs work to compute in `cache`.
    #[must_use]
    pub fn with_cache(mut self, cache: Arc<dyn AnalysisCache>) -> Self {
        self.cache = Some(cache);
        self
    }
}

/// Builds the scopes of a file.
pub trait ScopeAnalysis: Send + Sync {
    /// The scopes of `unit`, whose tree is `tree`.
    fn analyze(&self, unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes>;

    /// The builtin names of `environments`.
    fn builtins(&self, environments: &BTreeSet<String>) -> BTreeSet<String>;

    /// The analysis that knows `project`, or none when this one is already the one to use.
    fn for_project(&self, _project: &ProjectContext) -> Option<Arc<dyn ScopeAnalysis>> {
        None
    }

    /// A digest of what the project adds to the analysis, empty when it adds nothing.
    fn project_digest(&self) -> String {
        String::new()
    }

    /// Whether the JSX of `unit`, whose tree is `tree`, creates DOM elements, as Solid does,
    /// rather than elements of a virtual DOM, which is the default.
    fn creates_dom_from_jsx(&self, _unit: &SourceUnit, _tree: &SyntaxNode) -> bool {
        false
    }

    /// The base classes of the classes of the project, by class name.
    fn project_class_bases(&self) -> BTreeMap<String, Vec<String>> {
        BTreeMap::new()
    }

    /// The module names each directory of the project offers, by directory; empty when the
    /// analysis does not know the project.
    fn project_modules(&self) -> BTreeMap<String, BTreeSet<String>> {
        BTreeMap::new()
    }
}

/// A [`ScopeAnalysis`] for a language without scopes: every unit is empty.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoScopes;

impl ScopeAnalysis for NoScopes {
    fn analyze(&self, _unit: &SourceUnit, _tree: &SyntaxNode) -> Arc<UnitScopes> {
        Arc::new(UnitScopes::empty())
    }

    fn builtins(&self, _environments: &BTreeSet<String>) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

/// The graphs of a file and the findings of the bodies that could not be lowered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlFlowResult {
    /// One graph for each body.
    pub graphs: Vec<ControlFlowGraph>,
    /// The bodies that failed.
    pub failures: Vec<AnalysisFinding>,
}

/// Lowers the bodies of a file to control-flow graphs.
pub trait ControlFlowLowering: Send + Sync {
    /// The graphs of `unit`, whose tree is `tree`.
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult;

    /// The lowering that knows `project`, or none when this one is already the one to use.
    fn for_project(&self, _project: &ProjectContext) -> Option<Arc<dyn ControlFlowLowering>> {
        None
    }

    /// A digest of what the project adds to the lowering, empty when it adds nothing.
    fn project_digest(&self) -> String {
        String::new()
    }
}

/// Summarizes a parsed file.
pub trait FileSummarizer: Send + Sync {
    /// The summary of `unit`, whose tree is `tree`.
    fn summarize(&self, unit: &SourceUnit, tree: &SyntaxNode) -> FileSummary;

    /// The names that the text of `unit` declares and its tree does not show, which the scopes of
    /// a file that a rule reads from another one hold; none by default. A language that gives
    /// some hashes them into [`FileSummary::types_digest`], so that the keys hold them.
    fn declared_names(&self, _unit: &SourceUnit) -> std::collections::BTreeSet<String> {
        std::collections::BTreeSet::new()
    }

    /// The patterns (`*` and a suffix) of the files of the project that no rule analyses but that
    /// use names of the language, such as the sources of a compiled dialect. Only the rules that
    /// ask whether a name is used read them.
    fn name_only_patterns(&self) -> &'static [&'static str] {
        &[]
    }

    /// The names that the file at `path` with `text` uses, when it is one of
    /// [`Self::name_only_patterns`]; none for any other file.
    fn names_used<'t>(&self, _path: &str, _text: &'t str) -> Vec<&'t str> {
        Vec::new()
    }
}

/// What the type facts read of files that are not analysed.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OutsideReads {
    /// A digest of what they read for each file that reads any, part of the key of its outcome.
    pub files: BTreeMap<String, String>,
    /// What a later run checks before it takes the outcomes of the whole run from the cache.
    pub record: String,
}

/// Links the summaries of a project into dependency edges.
pub trait DependencyResolver: Send + Sync {
    /// The edges between `summaries`.
    fn resolve(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge>;

    /// The edges along which a taint rule reads other files, `resolve`'s by default.
    fn flow_edges(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        self.resolve(summaries)
    }

    /// What the type facts read for the files of `summaries` through files that have no summary
    /// here, such as those the run leaves out; nothing by default.
    fn outside_reads(&self, _summaries: &[FileSummary]) -> OutsideReads {
        OutsideReads::default()
    }

    /// [`Self::outside_reads`] for the keys of the units at `units` alone, which a check after an
    /// edit asks for: each of them reads the same as there, and the record may leave out the rest.
    fn outside_reads_of(&self, summaries: &[FileSummary], units: &BTreeSet<String>) -> OutsideReads {
        let _ = units;
        self.outside_reads(summaries)
    }

    /// Whether what [`Self::outside_reads`] wrote in `record` still holds.
    fn outside_unchanged(&self, _record: &str) -> bool {
        true
    }

    /// The files that start the program, none by default.
    fn entry_files(&self) -> BTreeSet<String> {
        BTreeSet::new()
    }

    /// The module a file belongs to, none by default.
    fn module_of(&self, _path: &str) -> Option<String> {
        None
    }
}

/// What the dependency analysis of one language needs.
#[derive(Clone)]
pub struct DependencySupport {
    /// The language.
    pub language: AnalysisLanguage,
    /// Summarizes the files of the language.
    pub summarizer: Arc<dyn FileSummarizer>,
    /// Resolves the dependencies of the language.
    pub resolver: Arc<dyn DependencyResolver>,
}

/// Tells which findings the source hides with a comment or another marker.
pub trait SuppressionDeclared {
    /// Whether the file hides rule `rule_id` at `span`.
    fn hides(&self, rule_id: &str, span: &Span) -> bool;

    /// Whether `span` lies in test code that the file declares (a `#[cfg(test)]` module, a test
    /// function) or the file is test code by its path; nothing is test code by default. A rule
    /// with `test-code = "skip"` drops its matches there.
    fn is_test_code(&self, _span: &Span) -> bool {
        false
    }
}

/// Reads the suppressions of a file.
pub trait FindingSuppression: Send + Sync {
    /// The suppressions `unit` declares, whose tree is `tree`.
    fn read(&self, unit: &SourceUnit, tree: &SyntaxNode) -> Box<dyn SuppressionDeclared>;

    /// What the files of the whole run declare about each other, such as a parent module that
    /// declares a file as test code, which no per-file run sees: true for a finding the project
    /// hides. `units` are every unit of the run in this language; nothing is hidden by default.
    fn project(&self, _units: &[SourceUnit]) -> ProjectHides {
        Box::new(|_| false)
    }

    /// Like [`Self::project`], for the findings that lie in test code the whole run knows about:
    /// true for a finding that is test code, which no per-file run sees. Nothing is by default.
    fn project_test_code(&self, _units: &[SourceUnit]) -> ProjectHides {
        Box::new(|_| false)
    }
}

/// Whether the project hides a finding; see [`FindingSuppression::project`].
pub type ProjectHides = Box<dyn Fn(&AnalysisFinding) -> bool + Send + Sync>;

/// Answers the type of expressions.
pub trait TypeResolver: Send + Sync {
    /// The type of each of `expressions` that is known.
    fn types_of(&self, unit: &SourceUnit, expressions: &[Span]) -> ExpressionTypes;
}

/// Answers type facts for the spans of a file.
pub trait TypeFacts: Send + Sync {
    /// The facts of `kinds` for `spans` of `unit`, for a caller that holds no tree of it.
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        self.facts_in(unit, None, spans, kinds)
    }

    /// [`Self::facts_of`] for a caller that may hold `tree`, which is what the frontend of the
    /// unit's language gives for its text and reported no diagnostic for. Facts that would parse
    /// the unit read `tree` instead, so no second tree is held; with none they parse it, and the
    /// answer is the same. Facts implement this one, so a type that wraps facts passes the tree on.
    fn facts_in(&self, unit: &SourceUnit, tree: Option<&SyntaxNode>, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts>;

    /// Whether the facts of a span are the same whatever other spans are asked about in the same
    /// call. Then the spans of several rules are asked about at once, and each rule is shown its
    /// own; else each different set of spans is a call of its own, which is the default.
    fn answers_spans_alone(&self) -> bool {
        false
    }

    /// The facts that know `project`, or none when these are already the ones to use.
    fn for_project(&self, _project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        None
    }

    /// Starts, in the background and without waiting, the work the facts of a file need that
    /// every file shares, for a run that knows some file is analysed. Nothing by default; the
    /// facts must give the same answers whether or not this was called.
    fn prefetch(&self) {}

    /// [`Self::prefetch`] for a run whose units `missed` are analysed again: the facts that can
    /// serve those units from the cache start nothing. Starts the shared work by default.
    fn prefetch_missed(&self, _missed: &[&SourceUnit]) {
        self.prefetch();
    }

    /// Loads, on the calling thread, what [`Self::prefetch_missed`] would start for the files among
    /// `units`, all that a run analyses, that no run has analysed as they are now: the run then
    /// misses them for sure, so the load can go beside the preparation that finds the other misses.
    /// Nothing by default, and nothing when no such file needs it.
    fn load_ahead(&self, _units: &[&SourceUnit]) {}

    /// [`Self::load_ahead`] decided before anything is read of what the other files declare: the
    /// load that the files among `units` are sure to need, for the caller to run beside the rest of
    /// the run. The decision is made before this returns, on the calling thread, and reads nothing
    /// of the other files. It may give a load only where [`Self::load_ahead`] would load; where it
    /// cannot tell that from a unit alone it gives none and leaves the unit to
    /// [`Self::load_ahead`]. Nothing by default.
    fn load_early(&self, _units: &[&SourceUnit]) -> Option<Box<dyn FnOnce() + Send>> {
        None
    }

    /// Works ahead of the first ask about `unit`, of which the rules of the run will ask `kinds`.
    /// May block for as long as the work takes: the run calls it on a thread of its own, when the
    /// rules of the unit run in groups, and an ask waits for what it is working on. Nothing by
    /// default.
    fn work_ahead(&self, _unit: &SourceUnit, _kinds: &BTreeSet<FactKind>) {}

    /// A digest of what the project adds to the facts, empty when it adds nothing.
    fn project_digest(&self) -> String {
        String::new()
    }

    /// A digest of what the facts of `unit` read of the other files, which is part of the key of
    /// its cached result when a rule reads those facts. Empty when they read nothing of other
    /// files, so an edit to another file leaves the key as it was.
    fn unit_digest(&self, _unit: &SourceUnit) -> String {
        String::new()
    }

    /// Whether every value of the expression of exactly `span`, in `unit` whose tree is `tree` when
    /// the caller has it, is written as its identity alone, such as `Name@hash`: nothing of what
    /// the object holds. False where the facts cannot prove it, and for every language that does
    /// not answer.
    fn text_is_identity(&self, _unit: &SourceUnit, _tree: Option<&SyntaxNode>, _span: Span) -> bool {
        false
    }

    /// Whether an implicit identity or reference conversion takes a value of type `from` to type
    /// `to`. `Some(false)` only when both types and every supertype on the way are fully known;
    /// none when the facts cannot tell, and for every language that does not answer.
    fn reference_conversion(&self, _from: &TypeRef, _to: &TypeRef) -> Option<bool> {
        None
    }

    /// What the project that builds `unit` says about how it is built, when the language has
    /// project files and `unit` belongs to one.
    fn project_properties(&self, _unit: &SourceUnit) -> Option<ProjectProperties> {
        None
    }

    /// What the project of `unit` is built for, when the language reads it.
    fn build_targets(&self, _unit: &SourceUnit) -> Option<BuildTargets> {
        None
    }

    /// The display type of each of `expressions`, from the [`FactKind::Type`] facts.
    fn types_of(&self, unit: &SourceUnit, expressions: &[Span]) -> ExpressionTypes {
        let facts = self.facts_of(unit, expressions, &BTreeSet::from([FactKind::Type]));
        let types = expressions
            .iter()
            .filter_map(|span| {
                let known: &SpanFacts = facts.at(span);
                known.ty.as_ref().map(|ty| (*span, ty.display()))
            })
            .collect();
        ExpressionTypes { types }
    }
}
