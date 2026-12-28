//! The type facts of Kotlin files, as 0.12.x `NativeJvmTypeFacts` gives them for Kotlin: a unit is
//! parsed, its names are resolved on the Kotlin scope model, and the classes of the project's
//! Kotlin and Java sources and of the libraries and the JDK give the types. Only what resolves to a
//! declared type is typed; what needs full Kotlin inference stays unknown.
mod exprs;
mod model;
pub(crate) mod names;
mod nullness;
mod typer;

use super::classes::JvmLibrary;
use super::facts::FactTable;
use super::index::{Dialect, Indexed, JvmIndex, ProjectIndex};
use super::model::JvmClass;
use super::typed_unit::{LastUnit, TypedUnit};
use super::typer::Typer;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, ScopeAnalysis, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

use crate::domain::kotlin_scopes::KotlinScopes;

/// The Kotlin type facts: none until [`TypeFacts::for_project`] gives the project.
pub struct KotlinTypeFacts {
    index: Arc<JvmIndex>,
    java: Arc<dyn LanguageFrontend>,
    project: Option<Project>,
    typed: LastUnit<Option<TypedUnit>>,
}

struct Project {
    index: Arc<ProjectIndex>,
    /// Parses a file whose tree the index did not keep; none when the files were given as trees.
    frontend: Option<Arc<dyn LanguageFrontend>>,
}

impl KotlinTypeFacts {
    /// The facts over a library, which parse the project's Java files with `java`; they know no
    /// file yet.
    #[must_use]
    pub fn new(library: Arc<dyn JvmLibrary>, java: Arc<dyn LanguageFrontend>) -> Self {
        Self::sharing(Arc::new(JvmIndex::new(library, env!("CARGO_PKG_VERSION"))), java)
    }

    /// [`KotlinTypeFacts::new`] over the library of `index`, which the Java facts of the run share.
    #[must_use]
    pub fn sharing(index: Arc<JvmIndex>, java: Arc<dyn LanguageFrontend>) -> Self {
        Self { index, java, project: None, typed: LastUnit::default() }
    }

    /// The facts of the Kotlin files `trees` by path, which also see the classes of the Java
    /// files `java_trees`, over the library.
    #[must_use]
    pub fn of(&self, trees: BTreeMap<String, SyntaxNode>, java_trees: &BTreeMap<String, SyntaxNode>) -> Self {
        let index = ProjectIndex::of_trees(self.index.library(), Dialect::Kotlin, trees, java_trees);
        self.over(Project { index: Arc::new(index), frontend: None })
    }

    fn over(&self, project: Project) -> Self {
        Self { index: Arc::clone(&self.index), java: Arc::clone(&self.java), project: Some(project), typed: LastUnit::default() }
    }

    fn typed(&self, project: &Project, unit: &SourceUnit, file: &Indexed<'_>, given: Option<&SyntaxNode>) -> Arc<Option<TypedUnit>> {
        self.typed.of(unit, || file.with_tree(unit, project.frontend.as_ref(), given, |tree| TypedUnit::new(typed_kotlin(&project.index, unit, tree))))
    }
}

/// Types the Kotlin unit `tree` over the classes of `project`.
fn typed_kotlin(project: &ProjectIndex, unit: &SourceUnit, tree: &SyntaxNode) -> Typer {
    let own: HashSet<String> = model::declared_names(tree).into_iter().collect();
    let exists = |name: &str| own.contains(name) || project.classes.exists(name);
    let unit_model = model::read_unit(tree, &exists);
    let local = unit_model.declared().into_iter().map(|(name, class)| (name, Arc::new(class))).collect();
    let scopes = KotlinScopes::new(Arc::new(|_: &BTreeSet<String>| BTreeSet::new())).analyze(unit, tree);
    let base = Typer::new(project.classes.with_local(local), unit_model.scope.clone(), Vec::new());
    typer::KotlinTyper::new(base, &scopes).run(&unit_model)
}

/// The binary names of the top-level classes of the Kotlin unit `tree`.
pub(super) fn declared_names(tree: &SyntaxNode) -> Vec<String> {
    model::declared_names(tree)
}

/// The classes the Kotlin unit `tree` declares, by binary name; `exists` tells what classes the
/// rest of the world has.
pub(super) fn declared_classes(tree: &SyntaxNode, exists: &dyn Fn(&str) -> bool) -> HashMap<String, JvmClass> {
    model::read_unit(tree, exists).declared()
}

impl KotlinTypeFacts {
    /// The facts of `kinds` for `spans` of `unit`, whose tree is `tree` when the caller has it.
    fn answer(&self, unit: &SourceUnit, tree: Option<&SyntaxNode>, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = &self.project else { return Arc::new(UnitTypeFacts::default()) };
        let file = project.index.file(unit.path(), Dialect::Kotlin).filter(|_| super::asks(spans, kinds));
        let Some(file) = file else { return Arc::new(UnitTypeFacts::default()) };
        let typed = self.typed(project, unit, &file, tree);
        let Some(typed) = typed.as_ref() else { return Arc::new(UnitTypeFacts::default()) };
        log::debug!("event=native-type-facts language=kotlin spans={}", spans.len());
        Arc::new(FactTable { unit: typed, class_declaration_types: false }.answer(spans, kinds))
    }
}

impl TypeFacts for KotlinTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        self.answer(unit, None, spans, kinds)
    }

    fn facts_in(&self, unit: &SourceUnit, tree: &SyntaxNode, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        self.answer(unit, Some(tree), spans, kinds)
    }

    fn answers_spans_alone(&self) -> bool {
        true
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let index = self.index.of_project(project, &self.java, &project.frontend);
        Some(Arc::new(self.over(Project { index, frontend: Some(Arc::clone(&project.frontend)) })))
    }

    fn project_digest(&self) -> String {
        self.project.as_ref().map(|project| project.index.digest()).unwrap_or_default()
    }
}
