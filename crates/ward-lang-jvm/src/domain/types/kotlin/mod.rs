//! The type facts of Kotlin files, as 0.12.x `NativeJvmTypeFacts` gives them for Kotlin: a unit is
//! parsed, its names are resolved on the Kotlin scope model, and the classes of the project's
//! Kotlin and Java sources and of the libraries and the JDK give the types. Only what resolves to a
//! declared type is typed; what needs full Kotlin inference stays unknown.
mod exprs;
mod model;
pub(crate) mod names;
mod nullness;
mod typer;

use super::classes::{Classes, JvmLibrary};
use super::facts::FactTable;
use super::model::JvmClass;
use super::typed_unit::{LastUnit, TypedUnit};
use super::typer::Typer;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, ScopeAnalysis, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

use crate::domain::kotlin_scopes::KotlinScopes;

/// The Kotlin type facts: none until [`TypeFacts::for_project`] gives the project.
pub struct KotlinTypeFacts {
    library: Arc<dyn JvmLibrary>,
    java: Arc<dyn LanguageFrontend>,
    project: Option<Project>,
    typed: LastUnit<TypedUnit>,
}

struct Project {
    classes: Classes,
    trees: BTreeMap<String, SyntaxNode>,
}

impl KotlinTypeFacts {
    /// The facts over a library, which parse the project's Java files with `java`; they know no
    /// file yet.
    #[must_use]
    pub fn new(library: Arc<dyn JvmLibrary>, java: Arc<dyn LanguageFrontend>) -> Self {
        Self { library, java, project: None, typed: LastUnit::default() }
    }

    /// The facts of the Kotlin files `trees` by path, which also see the classes of the Java
    /// files `java_trees`, over the library.
    #[must_use]
    pub fn of(&self, trees: BTreeMap<String, SyntaxNode>, java_trees: &BTreeMap<String, SyntaxNode>) -> Self {
        let classes = super::project_classes(&self.library, java_trees, &trees, &super::package_scopes(java_trees));
        Self { library: Arc::clone(&self.library), java: Arc::clone(&self.java), project: Some(Project { classes, trees }), typed: LastUnit::default() }
    }

    fn typed(&self, project: &Project, unit: &SourceUnit, tree: &SyntaxNode) -> Arc<TypedUnit> {
        self.typed.of(unit, || TypedUnit::new(typed_kotlin(project, unit, tree)))
    }
}

/// Types the Kotlin unit `tree` over the classes of `project`.
fn typed_kotlin(project: &Project, unit: &SourceUnit, tree: &SyntaxNode) -> Typer {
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

impl TypeFacts for KotlinTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = &self.project else { return Arc::new(UnitTypeFacts::default()) };
        let Some(tree) = super::asked_tree(&project.trees, unit, spans, kinds) else { return Arc::new(UnitTypeFacts::default()) };
        let typed = self.typed(project, unit, tree);
        log::debug!("event=native-type-facts language=kotlin spans={}", spans.len());
        Arc::new(FactTable { unit: &typed, class_declaration_types: false }.answer(spans, kinds))
    }

    fn answers_spans_alone(&self) -> bool {
        true
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let parsed = |language: AnalysisLanguage, frontend: &Arc<dyn LanguageFrontend>| super::parsed_trees(project, language, frontend);
        let java_trees = parsed(AnalysisLanguage::Java, &self.java);
        Some(Arc::new(self.of(parsed(AnalysisLanguage::Kotlin, &project.frontend), &java_trees)))
    }

    fn project_digest(&self) -> String {
        self.project.as_ref().map(|project| project.classes.project_digest()).unwrap_or_default()
    }
}
