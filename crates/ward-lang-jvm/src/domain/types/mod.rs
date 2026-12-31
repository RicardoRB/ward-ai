//! The type facts of Java files, as `JavaTypeFacts` gives them with no compiler and no process: a
//! unit is parsed, its names are resolved, and the classes of the project's sources and of the
//! libraries and the JDK (read from class files through the [`JvmLibrary`] port) give the types.
//! A fact it cannot determine is left out.
mod assign;
mod classes;
mod bytecode;
mod classfile;
pub(crate) mod equality;
mod equals_facts;
mod facts;
pub(crate) mod held;
mod hierarchy;
mod holds;
mod index;
mod infer;
pub(crate) mod jtype;
pub(crate) mod kotlin;
mod literals;
pub(crate) mod members;
mod model;
mod modifiers;
mod opaque;
mod overload;
mod refs;
mod scope;
mod signature;
mod signature_match;
mod source;
pub(crate) mod syntax;
mod typed_unit;
mod typer;
mod written;

pub use classes::JvmLibrary;
pub use index::{JvmIndex, ProjectIndex};
#[cfg(test)]
pub(crate) use index::probe;
pub(crate) use model::NULLABLE_BOUND;
pub use kotlin::KotlinTypeFacts;

use facts::FactTable;
use index::{Dialect, Indexed, package_of};
use jtype::JType;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use typed_unit::{LastUnit, TypedUnit};
use typer::Typer;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

/// The Java type facts: none until [`TypeFacts::for_project`] gives the project.
pub struct JavaTypeFacts {
    index: Arc<JvmIndex>,
    kotlin: Arc<dyn LanguageFrontend>,
    project: Option<Project>,
    typed: LastUnit<Option<TypedUnit>>,
}

struct Project {
    index: Arc<ProjectIndex>,
    /// Parses a file whose tree the index did not keep; none when the files were given as trees.
    frontend: Option<Arc<dyn LanguageFrontend>>,
}

impl JavaTypeFacts {
    /// The facts over a library, which parse the project's Kotlin files with `kotlin`; they know
    /// no file yet.
    #[must_use]
    pub fn new(library: Arc<dyn JvmLibrary>, kotlin: Arc<dyn LanguageFrontend>) -> Self {
        Self::sharing(Arc::new(JvmIndex::new(library, env!("CARGO_PKG_VERSION"))), kotlin)
    }

    /// [`JavaTypeFacts::new`] over the library of `index`, which the Kotlin facts of the run share.
    #[must_use]
    pub fn sharing(index: Arc<JvmIndex>, kotlin: Arc<dyn LanguageFrontend>) -> Self {
        Self { index, kotlin, project: None, typed: LastUnit::default() }
    }

    /// The facts of the Java files `trees` by path, which also see the classes of the Kotlin
    /// files `kotlin_trees`, over the library.
    #[must_use]
    pub fn of(&self, trees: BTreeMap<String, SyntaxNode>, kotlin_trees: &BTreeMap<String, SyntaxNode>) -> Self {
        let index = ProjectIndex::of_trees(self.index.library(), Dialect::Java, trees, kotlin_trees);
        self.over(Project { index: Arc::new(index), frontend: None })
    }

    fn over(&self, project: Project) -> Self {
        Self { index: Arc::clone(&self.index), kotlin: Arc::clone(&self.kotlin), project: Some(project), typed: LastUnit::default() }
    }

    /// Whether the expression of exactly `span` is of a class whose text shows nothing of its
    /// content.
    fn identity_text(&self, project: &Project, unit: &SourceUnit, tree: Option<&SyntaxNode>, span: Span) -> bool {
        let Some(file) = project.index.file(unit.path(), Dialect::Java) else { return false };
        let typed = self.typed(project, unit, &file, tree);
        let Some(typed) = typed.as_ref() else { return false };
        let Some(JType::Class { name, .. }) = typed.typer.expressions.get(&typer::key(&span)).and_then(|found| found.ty.as_ref()) else { return false };
        project.index.declarations.opaque(&typed.typer.classes, name)
    }

    fn typed(&self, project: &Project, unit: &SourceUnit, file: &Indexed<'_>, given: Option<&SyntaxNode>) -> Arc<Option<TypedUnit>> {
        self.typed.of(unit, || file.with_tree(unit, project.frontend.as_ref(), given, |tree| TypedUnit::new(typed_java(&project.index, unit, tree))))
    }
}

/// Types the Java unit `tree` over the classes of `project`.
fn typed_java(project: &ProjectIndex, unit: &SourceUnit, tree: &SyntaxNode) -> Typer {
    let own: HashSet<String> = source::declared_names(tree).into_iter().collect();
    let exists = |name: &str| own.contains(name) || project.classes.exists(name);
    let model = source::read_unit(tree, &exists);
    let package = model.scope.package().to_owned();
    let annotations = package_of(&project.packages, unit.path(), &package);
    let local = model.declared().into_iter().map(|(name, class)| (name, Arc::new(source::with_package_scopes(&class, &annotations)))).collect();
    let mut typer = Typer::new(project.classes.with_local(local), model.scope.clone(), annotations);
    typer.run(&model);
    typer.note_static_imports(tree);
    typer
}

/// The facts of `kinds` for `spans` of the file of `dialect` that `project` indexed at the path of
/// `unit`, which `typed` types; none when nothing is asked, or the file is unknown or not typed.
/// `class_declaration_types` is that of [`FactTable`].
fn facts_of_indexed(
    project: &ProjectIndex,
    unit: &SourceUnit,
    dialect: Dialect,
    spans: &[Span],
    kinds: &BTreeSet<FactKind>,
    class_declaration_types: bool,
    typed: impl FnOnce(&Indexed<'_>) -> Arc<Option<TypedUnit>>,
) -> Arc<UnitTypeFacts> {
    let asked = !spans.is_empty() && !kinds.is_empty();
    let Some(file) = project.file(unit.path(), dialect).filter(|_| asked) else { return Arc::default() };
    let typed = typed(&file);
    let Some(typed) = typed.as_ref() else { return Arc::default() };
    Arc::new(FactTable { unit: typed, class_declaration_types }.answer(spans, kinds))
}

impl TypeFacts for JavaTypeFacts {
    fn facts_in(&self, unit: &SourceUnit, tree: Option<&SyntaxNode>, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = &self.project else { return Arc::default() };
        facts_of_indexed(&project.index, unit, Dialect::Java, spans, kinds, true, |file| self.typed(project, unit, file, tree))
    }

    fn answers_spans_alone(&self) -> bool {
        true
    }

    fn text_is_identity(&self, unit: &SourceUnit, tree: Option<&SyntaxNode>, span: Span) -> bool {
        self.project.as_ref().is_some_and(|project| self.identity_text(project, unit, tree, span))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let index = self.index.of_project(project, &project.frontend, &self.kotlin);
        Some(Arc::new(self.over(Project { index, frontend: Some(Arc::clone(&project.frontend)) })))
    }

    fn project_digest(&self) -> String {
        self.project.as_ref().map(|project| project.index.digest()).unwrap_or_default()
    }
}
