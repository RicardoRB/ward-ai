//! What the engine knows of the frontend of one language.
use super::parse_faults::ParseFaults;
use crate::domain::rule::RuleCapability;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{
    AnalysisCache, ControlFlowLowering, FileWork, FindingSuppression, LanguageFrontend, NodeCount, ParseResult, ProjectContext,
    ScopeAnalysis, SuppressionDeclared, TypeFacts, UntimedFileWork, WorkLimit,
};

/// The frontend of a language and the capabilities it provides.
#[derive(Clone)]
pub struct FrontendSupport {
    language: AnalysisLanguage,
    capabilities: BTreeSet<RuleCapability>,
    frontend: Arc<dyn LanguageFrontend>,
    suppression: Arc<dyn FindingSuppression>,
    type_facts: Option<Arc<dyn TypeFacts>>,
    scopes: Option<Arc<dyn ScopeAnalysis>>,
    flow: Option<Arc<dyn ControlFlowLowering>>,
    manifests: BTreeSet<String>,
    project_languages: BTreeSet<AnalysisLanguage>,
    work: Arc<dyn FileWork>,
    cache: Option<Arc<dyn AnalysisCache>>,
    /// The file of each parse that panicked, in order; the clones of one support share it.
    panicked: Arc<Mutex<Vec<String>>>,
    /// Where the panics of the frontend that the project indexes parse with are recorded.
    faults: Option<ParseFaults>,
    /// The files the indexes lack, a part of the project digest; see `FaultedRun::seal`.
    lacking: String,
    /// [`Self::project_digest`] once computed; the clones of one support share it.
    digest: Arc<OnceLock<String>>,
}

/// A suppression that hides nothing.
struct HidesNothing;

struct NoneDeclared;

impl SuppressionDeclared for NoneDeclared {
    fn hides(&self, _rule_id: &str, _span: &Span) -> bool {
        false
    }
}

impl FindingSuppression for HidesNothing {
    fn read(&self, _unit: &SourceUnit, _tree: &SyntaxNode) -> Box<dyn SuppressionDeclared> {
        Box::new(NoneDeclared)
    }
}

// Configuring the support.
impl FrontendSupport {
    /// A frontend that provides the syntax tree.
    #[must_use]
    pub fn new(language: AnalysisLanguage, frontend: Arc<dyn LanguageFrontend>) -> Self {
        Self {
            language,
            capabilities: BTreeSet::from([RuleCapability::Syntax]),
            frontend,
            suppression: Arc::new(HidesNothing),
            type_facts: None,
            scopes: None,
            flow: None,
            manifests: BTreeSet::new(),
            project_languages: BTreeSet::new(),
            work: Arc::new(UntimedFileWork),
            cache: None,
            panicked: Arc::default(),
            faults: None,
            lacking: String::new(),
            digest: Arc::default(),
        }
    }

    /// The same frontend whose project work that no file owns (such as loading the compiler's
    /// facts) is timed in `work`.
    #[must_use]
    pub fn with_work(mut self, work: Arc<dyn FileWork>) -> Self {
        self.work = work;
        self
    }

    /// The same frontend whose project facts may be kept in `cache` between runs.
    #[must_use]
    pub fn with_cache(mut self, cache: Arc<dyn AnalysisCache>) -> Self {
        self.cache = Some(cache);
        self
    }

    /// The same frontend with more capabilities.
    #[must_use]
    pub fn with_capabilities(mut self, more: impl IntoIterator<Item = RuleCapability>) -> Self {
        self.capabilities.extend(more);
        self
    }

    /// The same frontend with the suppressions its files declare.
    #[must_use]
    pub fn with_suppression(mut self, suppression: Arc<dyn FindingSuppression>) -> Self {
        self.suppression = suppression;
        self
    }

    /// The same frontend with the type facts of its language, which gives it the `Types`
    /// capability.
    #[must_use]
    pub fn with_type_facts(mut self, facts: Arc<dyn TypeFacts>) -> Self {
        self.capabilities.insert(RuleCapability::Types);
        self.type_facts = Some(facts);
        self.digest = Arc::default();
        self
    }

    /// The same frontend with the scope analysis of its language, which gives it the `Scopes`
    /// capability.
    #[must_use]
    pub fn with_scopes(mut self, scopes: Arc<dyn ScopeAnalysis>) -> Self {
        self.capabilities.insert(RuleCapability::Scopes);
        self.scopes = Some(scopes);
        self.digest = Arc::default();
        self
    }

    /// The same frontend with the control-flow lowering of its language, which gives it the `Cfg`
    /// capability.
    #[must_use]
    pub fn with_flow(mut self, flow: Arc<dyn ControlFlowLowering>) -> Self {
        self.capabilities.insert(RuleCapability::Cfg);
        self.flow = Some(flow);
        self.digest = Arc::default();
        self
    }

    /// The same frontend with the file names its project checks read as manifests, such as
    /// `package.json`; a name may be a `prefix*suffix` glob.
    #[must_use]
    pub fn with_manifests(mut self, names: impl IntoIterator<Item = String>) -> Self {
        self.manifests.extend(names);
        self
    }
}

// Choosing the projects and units the support serves.
impl FrontendSupport {
    /// The file names the project checks of the language read as manifests, in order.
    #[must_use]
    pub const fn manifests(&self) -> &BTreeSet<String> {
        &self.manifests
    }

    /// The same frontend with the scope analysis, the lowering and the type facts that also know the project: its
    /// files, and what they declare for each other.
    #[must_use]
    pub fn for_project(&self, project: &ProjectContext) -> Self {
        let mut projected = self.clone();
        projected.digest = Arc::default();
        projected.scopes = self
            .scopes
            .as_ref()
            .map(|scopes| scopes.for_project(project).unwrap_or_else(|| Arc::clone(scopes)));
        projected.flow = self
            .flow
            .as_ref()
            .map(|flow| flow.for_project(project).unwrap_or_else(|| Arc::clone(flow)));
        projected.type_facts = self
            .type_facts
            .as_ref()
            .map(|facts| facts.for_project(project).unwrap_or_else(|| Arc::clone(facts)));
        projected
    }

    /// The same frontend whose project indexes go on without a file that a parse panics on, which
    /// `faults` records.
    #[must_use]
    pub fn with_faults(mut self, faults: ParseFaults) -> Self {
        self.faults = Some(faults);
        self
    }

    /// The same frontend whose project digest says that its indexes lack the files of `lacking`,
    /// which `FaultedRun::seal` gives. One that lacks none and is given none keeps the digest it
    /// has, which some languages take long to make.
    #[must_use]
    pub fn lacking(mut self, lacking: &str) -> Self {
        if self.lacking != lacking {
            lacking.clone_into(&mut self.lacking);
            self.digest = Arc::default();
        }
        self
    }

    /// The same frontend parsing with `frontend`.
    #[must_use]
    pub fn with_frontend(mut self, frontend: Arc<dyn LanguageFrontend>) -> Self {
        self.frontend = frontend;
        self
    }

    /// The same frontend, knowing the project made of `units` and the other `files` by path; its
    /// per-file project work runs on the threads of `limit`.
    #[must_use]
    pub fn for_units(&self, units: &[SourceUnit], files: &BTreeMap<String, String>, limit: &Arc<WorkLimit>) -> Self {
        let project = ProjectContext::new(units.to_vec(), files.clone(), self.shared_frontend(), Arc::clone(limit)).with_work(Arc::clone(&self.work));
        self.for_project(&match &self.cache {
            Some(cache) => project.with_cache(Arc::clone(cache)),
            None => project,
        })
    }

    /// The same frontend whose project checks also read the files of `languages`, as TypeScript's
    /// read the JavaScript files.
    #[must_use]
    pub fn with_project_languages(mut self, languages: impl IntoIterator<Item = AnalysisLanguage>) -> Self {
        self.project_languages.extend(languages);
        self
    }

    /// The other languages whose files the project checks of this language read too.
    #[must_use]
    pub const fn project_languages(&self) -> &BTreeSet<AnalysisLanguage> {
        &self.project_languages
    }
}

// Parsing and the facts of a unit.
impl FrontendSupport {
    /// The scope analysis of the language, when the frontend has one.
    #[must_use]
    pub fn scopes(&self) -> Option<&Arc<dyn ScopeAnalysis>> {
        self.scopes.as_ref()
    }

    /// The parse of `unit`, or none when the frontend panicked on it: as 0.12.x isolates a file
    /// whose frontend throws, the other files are still analysed.
    #[must_use]
    pub fn parse(&self, unit: &SourceUnit) -> Option<ParseResult> {
        let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.frontend.parse(unit)));
        if parsed.is_err() {
            self.panicked.lock().unwrap_or_else(PoisonError::into_inner).push(unit.path().to_owned());
            log::warn!("event=frontend-panic language={:?}", self.language);
        }
        parsed.ok()
    }

    /// How many parses of this support and of its clones have panicked.
    pub(super) fn panics(&self) -> usize {
        self.panicked.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    /// The files of the parses that panicked after the first `seen`: a file that had panicked
    /// before is among them when it panicked again.
    pub(super) fn panicked_since(&self, seen: usize) -> Vec<String> {
        self.panicked.lock().unwrap_or_else(PoisonError::into_inner).iter().skip(seen).cloned().collect()
    }

    /// The syntax nodes of `unit` up to `max_nodes` (#1250), or none when the frontend panicked on
    /// it: the frontend stops building at the limit, so a file over it is never held whole.
    #[must_use]
    pub fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> Option<NodeCount> {
        let counted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.frontend.count_nodes(unit, max_nodes)));
        if counted.is_err() {
            log::warn!("event=frontend-panic language={:?}", self.language);
        }
        counted.ok()
    }

    /// The control-flow lowering of the language, when the frontend has one.
    #[must_use]
    pub fn flow(&self) -> Option<&Arc<dyn ControlFlowLowering>> {
        self.flow.as_ref()
    }

    /// The type facts of the language, when the frontend has them.
    #[must_use]
    pub fn type_facts(&self) -> Option<&dyn TypeFacts> {
        self.type_facts.as_deref()
    }

    /// [`Self::type_facts`] for a thread that holds them on its own.
    pub(super) fn shared_type_facts(&self) -> Option<Arc<dyn TypeFacts>> {
        self.type_facts.clone()
    }

    /// What the files declare acceptable.
    #[must_use]
    pub fn suppression(&self) -> &dyn FindingSuppression {
        self.suppression.as_ref()
    }

    /// A digest of what the scopes, the lowering and the type facts of the language read of the
    /// whole project, files of other languages included; empty when they read nothing of it. It is
    /// part of the key of every unit of the language.
    #[must_use]
    pub fn project_digest(&self) -> &str {
        self.digest.get_or_init(|| {
            let scopes = self.scopes.as_ref().map(|scopes| scopes.project_digest()).unwrap_or_default();
            let flow = self.flow.as_ref().map(|flow| flow.project_digest()).unwrap_or_default();
            let facts = self.type_facts.as_ref().map(|facts| facts.project_digest()).unwrap_or_default();
            scopes + &flow + &facts + &self.lacking
        })
    }

    /// The language.
    #[must_use]
    pub const fn language(&self) -> AnalysisLanguage {
        self.language
    }

    /// Whether the frontend provides `capability`.
    #[must_use]
    pub fn provides(&self, capability: RuleCapability) -> bool {
        self.capabilities.contains(&capability)
    }

    /// The frontend that parses, for what parses again after the support is gone.
    #[must_use]
    pub fn shared_frontend(&self) -> Arc<dyn LanguageFrontend> {
        let frontend = Arc::clone(&self.frontend);
        match &self.faults {
            Some(faults) => faults.guard(frontend),
            None => frontend,
        }
    }

    /// The frontend that parses.
    #[must_use]
    pub fn frontend(&self) -> &dyn LanguageFrontend {
        self.frontend.as_ref()
    }
}
