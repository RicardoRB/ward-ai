//! What the frontend of a language derives from a unit besides its tree.
use std::any::{Any, TypeId};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ScopeAnalysis, TypeFacts};
use ward_analysis_api::domain::scope::UnitScopes;

/// The scopes of a unit and the analysis that built them.
#[derive(Clone)]
pub struct ScopeView {
    scopes: Arc<UnitScopes>,
    analysis: Arc<dyn ScopeAnalysis>,
}

impl ScopeView {
    /// A view of `scopes`, built by `analysis`.
    #[must_use]
    pub fn new(scopes: Arc<UnitScopes>, analysis: Arc<dyn ScopeAnalysis>) -> Self {
        Self { scopes, analysis }
    }

    /// The scopes without builtin names.
    #[must_use]
    pub fn scopes(&self) -> &UnitScopes {
        &self.scopes
    }

    /// The scopes with the builtin names of `environments` declared.
    #[must_use]
    pub fn scopes_in(&self, environments: &BTreeSet<String>) -> UnitScopes {
        self.scopes
            .with_builtins(&self.analysis.builtins(environments))
    }

    /// Whether the JSX of `unit`, whose tree is `tree`, creates DOM elements, not elements of a
    /// virtual DOM.
    #[must_use]
    pub fn creates_dom_from_jsx(&self, unit: &SourceUnit, tree: &SyntaxNode) -> bool {
        self.analysis.creates_dom_from_jsx(unit, tree)
    }

    /// The base classes of the classes of the project, by class name.
    #[must_use]
    pub fn project_class_bases(&self) -> std::collections::BTreeMap<String, Vec<String>> {
        self.analysis.project_class_bases()
    }

    /// The module names each directory of the project offers, by directory.
    #[must_use]
    pub fn project_modules(&self) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
        self.analysis.project_modules()
    }
}

/// The control-flow graphs of the bodies of a unit.
#[derive(Debug, Clone, Default)]
pub struct FlowView {
    /// One graph for each body.
    pub graphs: Vec<ControlFlowGraph>,
    /// The graphs of the files the unit depends on, directly or not, when the engine was given the
    /// dependency analysis of the language.
    pub related: crate::domain::flow::RelatedGraphs,
    /// The files the unit depends on that parsed, in path order; empty when `related` is.
    pub files: RelatedFiles,
    /// What the taint rules of this unit compute from its graphs alone, built once for all of them.
    pub taint: std::sync::Arc<crate::domain::flow::taint::FileShared>,
}

/// A file a unit depends on, which parses its syntax tree again when a check reads it.
pub struct RelatedFile {
    unit: SourceUnit,
    frontend: Arc<dyn LanguageFrontend>,
    /// The tree while a unit reads it, so that units analysed at the same time share it.
    tree: Mutex<Weak<SyntaxNode>>,
}

impl RelatedFile {
    /// The file `unit`, which `frontend` has parsed before.
    #[must_use]
    pub fn new(unit: SourceUnit, frontend: Arc<dyn LanguageFrontend>) -> Self {
        Self { unit, frontend, tree: Mutex::new(Weak::new()) }
    }

    /// The file.
    #[must_use]
    pub const fn unit(&self) -> &SourceUnit {
        &self.unit
    }

    /// The tree that a reader still holds, else the file parsed again. It goes with its last
    /// reader.
    fn tree(&self) -> Arc<SyntaxNode> {
        let mut held = self.tree.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tree) = held.upgrade() {
            return tree;
        }
        log::debug!("event=related-tree-parsed file={}", self.unit.path());
        let mut parsed = self.frontend.parse(&self.unit).tree;
        without_comments(&mut parsed);
        let tree = Arc::new(parsed);
        *held = Arc::downgrade(&tree);
        tree
    }
}

impl std::fmt::Debug for RelatedFile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("RelatedFile").field("unit", &self.unit.path()).finish_non_exhaustive()
    }
}

/// Whether `node` is a comment or text the lexer skipped.
pub(crate) fn is_comment(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "comment" | "skipped")
}

/// Removes the comments at any depth under `node`. A related file is read without them, so that
/// the key of the units that read it need not hold them.
fn without_comments(node: &mut SyntaxNode) {
    if node.children.iter().any(is_comment) {
        node.children.change(|nodes| nodes.retain(|child| !is_comment(child)));
    }
    node.children.iter_mut().for_each(without_comments);
}

/// The files one unit depends on, in path order, holding each tree that the unit has read for as
/// long as the views of the unit live.
#[derive(Debug, Clone, Default)]
pub struct RelatedFiles {
    files: Vec<ReadFile>,
    /// Whether a check has asked for a tree, shared by every copy of these files.
    asked: Arc<AtomicBool>,
}

/// A related file and the tree that the unit holds of it, once read.
#[derive(Debug, Clone)]
struct ReadFile {
    file: Arc<RelatedFile>,
    tree: OnceCell<Arc<SyntaxNode>>,
}

impl RelatedFiles {
    /// How many files there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether there is no file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The files, in path order, without their trees.
    pub fn units(&self) -> impl Iterator<Item = &SourceUnit> {
        self.files.iter().map(|read| read.file.unit())
    }

    /// The tree of the file at position `at`: the one way to a tree of a related file, which
    /// records that the unit reads trees, so that its outcome is cached under them too.
    ///
    /// # Panics
    ///
    /// When there is no file at `at`.
    #[must_use]
    pub fn tree(&self, at: usize) -> &SyntaxNode {
        self.asked.store(true, Ordering::Relaxed);
        let read = &self.files[at];
        read.tree.get_or_init(|| read.file.tree())
    }
}

impl FromIterator<Arc<RelatedFile>> for RelatedFiles {
    fn from_iter<I: IntoIterator<Item = Arc<RelatedFile>>>(files: I) -> Self {
        Self {
            files: files.into_iter().map(|file| ReadFile { file, tree: OnceCell::new() }).collect(),
            asked: Arc::default(),
        }
    }
}

impl RelatedFiles {
    /// Whether a check has asked for the tree of one of these files.
    #[must_use]
    pub(crate) fn read_a_tree(&self) -> bool {
        self.asked.load(Ordering::Relaxed)
    }
}

/// What several checks compute alike from one unit, such as a solved data flow, computed by the
/// first of them; it lives as long as the views of the unit.
#[derive(Clone, Default)]
pub struct SharedWork {
    done: RefCell<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

impl SharedWork {
    /// The work named by its type `T`: that of an earlier check of the unit, else what `compute`
    /// gives. Checks that share a `T` must compute it from the same inputs: the tree, the views and
    /// the facts of one [`FactNeed`](crate::domain::rule::FactNeed).
    pub fn once<T: Any + Send + Sync>(&self, compute: impl FnOnce() -> T) -> Arc<T> {
        let known = self.done.borrow().get(&TypeId::of::<T>()).cloned();
        if let Some(done) = known.and_then(|done| done.downcast::<T>().ok()) {
            return done;
        }
        let fresh = Arc::new(compute());
        let shared: Arc<dyn Any + Send + Sync> = Arc::<T>::clone(&fresh);
        self.done.borrow_mut().insert(TypeId::of::<T>(), shared);
        fresh
    }
}

/// The views of one unit that its frontend provides.
#[derive(Clone, Default)]
pub struct UnitViews {
    /// The scopes, when the frontend provides them.
    pub scopes: Option<ScopeView>,
    /// The control-flow graphs, when the frontend provides them.
    pub flow: Option<FlowView>,
    /// What the checks of the unit share.
    pub work: SharedWork,
    /// The type facts of the unit's language, for a check that asks them about a few places only;
    /// those a check reads of many it declares in its `needs`.
    pub types: Option<Arc<dyn TypeFacts>>,
}

#[cfg(test)]
mod related_tree_access;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use ward_analysis_api::domain::ir::{AnalysisLanguage, Span};
    use ward_analysis_api::domain::port::ParseResult;

    /// Counts the files it parses.
    #[derive(Default)]
    struct Counting(AtomicUsize);

    impl LanguageFrontend for Counting {
        fn parse(&self, _: &SourceUnit) -> ParseResult {
            self.0.fetch_add(1, Ordering::Relaxed);
            ParseResult { tree: SyntaxNode::leaf("program", Span::NOWHERE), diagnostics: Vec::new() }
        }
    }

    fn related() -> (Arc<Counting>, Arc<RelatedFile>) {
        let frontend = Arc::new(Counting::default());
        let unit = SourceUnit::new("a.ts", AnalysisLanguage::TypeScript, "").expect("unit");
        let file = Arc::new(RelatedFile::new(unit, frontend.clone()));
        (frontend, file)
    }

    fn view(file: &Arc<RelatedFile>) -> RelatedFiles {
        std::iter::once(file.clone()).collect()
    }

    #[test]
    fn a_tree_that_one_copy_of_the_files_reads_is_recorded_for_all_of_them() {
        let files = view(&related().1);
        let copy = files.clone();
        assert!(!files.read_a_tree(), "naming the files reads no tree");
        assert_eq!(files.units().count(), 1);
        assert!(!files.read_a_tree());
        assert_eq!(*copy.tree(0), SyntaxNode::leaf("program", Span::NOWHERE));
        assert!(files.read_a_tree());
    }

    #[test]
    fn a_tree_is_not_parsed_until_it_is_read() {
        let (frontend, file) = related();
        let files = view(&file);
        assert_eq!((files.len(), files.units().count()), (1, 1));
        assert_eq!(frontend.0.load(Ordering::Relaxed), 0);
        assert_eq!(files.tree(0).kind, "program");
        assert_eq!(frontend.0.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_tree_is_parsed_once_while_a_reader_holds_it() {
        let (frontend, file) = related();
        let (first, second) = (view(&file), view(&file));
        assert!(std::ptr::eq(first.tree(0), second.tree(0)), "two units share one tree");
        assert!(std::ptr::eq(first.tree(0), first.tree(0)));
        drop(first);
        assert_eq!(view(&file).tree(0).kind, "program", "the second reader still holds it");
        assert_eq!(frontend.0.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_tree_is_dropped_after_its_last_reader_and_parsed_again_for_the_next() {
        let (frontend, file) = related();
        let files = view(&file);
        let held = Arc::downgrade(&file.tree());
        assert!(held.upgrade().is_none(), "nothing keeps a tree that no unit holds");
        assert_eq!(files.tree(0).kind, "program");
        let held = Arc::downgrade(&file.tree());
        drop(files);
        assert!(held.upgrade().is_none());
        assert_eq!(view(&file).tree(0).kind, "program");
        assert_eq!(frontend.0.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn the_work_of_a_type_is_done_by_its_first_check_only() {
        let work = SharedWork::default();
        assert_eq!(*work.once(|| 1_u8), 1);
        assert_eq!(*work.once(|| -> u8 { panic!("computed twice") }), 1);
        assert_eq!(*work.once(|| "other work"), "other work");
        assert_eq!(*SharedWork::default().once(|| 2_u8), 2, "another unit computes its own");
    }
}
