//! The type facts of Kotlin files, as 0.12.x `NativeJvmTypeFacts` gives them for Kotlin: a unit is
//! parsed, its names are resolved on the Kotlin scope model, and the classes of the project's
//! Kotlin and Java sources and of the libraries and the JDK give the types. Only what resolves to a
//! declared type is typed; what needs full Kotlin inference stays unknown.
mod exprs;
mod model;
mod names;
mod nullness;
mod typer;

use super::classes::{Classes, JvmLibrary};
use super::facts::FactTable;
use super::model::JvmClass;
use super::typer::Typer;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, ScopeAnalysis, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

use crate::domain::kotlin_scopes::KotlinScopes;

/// The Kotlin type facts: none until [`TypeFacts::for_project`] gives the project.
pub struct KotlinTypeFacts {
    library: Arc<dyn JvmLibrary>,
    java: Arc<dyn LanguageFrontend>,
    project: Option<Project>,
    typed: Mutex<HashMap<(String, u64), Arc<Typer>>>,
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
        Self { library, java, project: None, typed: Mutex::new(HashMap::new()) }
    }

    /// The facts of the Kotlin files `trees` by path, which also see the classes of the Java
    /// files `java_trees`, over the library.
    #[must_use]
    pub fn of(&self, trees: BTreeMap<String, SyntaxNode>, java_trees: &BTreeMap<String, SyntaxNode>) -> Self {
        self.of_roots(trees, java_trees, &|_| true)
    }

    /// As [`Self::of`], where only the files `in_roots` accepts are looked up by class name.
    #[must_use]
    pub fn of_roots(&self, trees: BTreeMap<String, SyntaxNode>, java_trees: &BTreeMap<String, SyntaxNode>, in_roots: &dyn Fn(&str) -> bool) -> Self {
        let classes = super::project_classes(&self.library, java_trees, &trees, (&super::package_scopes(java_trees), in_roots));
        Self { library: Arc::clone(&self.library), java: Arc::clone(&self.java), project: Some(Project { classes, trees }), typed: Mutex::new(HashMap::new()) }
    }

    fn typed(&self, project: &Project, unit: &SourceUnit, tree: &SyntaxNode) -> Arc<Typer> {
        let mut hasher = DefaultHasher::new();
        unit.text().hash(&mut hasher);
        let id = (unit.path().to_owned(), hasher.finish());
        if let Some(known) = self.typed.lock().unwrap_or_else(PoisonError::into_inner).get(&id) {
            return Arc::clone(known);
        }
        let own: HashSet<String> = model::declared_names(tree).into_iter().collect();
        let exists = |name: &str| own.contains(name) || project.classes.exists(name);
        let unit_model = model::read_unit(tree, &exists);
        let local = unit_model.declared().into_iter().map(|(name, class)| (name, Arc::new(class))).collect();
        let scopes = KotlinScopes::new(Arc::new(|_: &BTreeSet<String>| BTreeSet::new())).analyze(unit, tree);
        let base = Typer::new(project.classes.with_local(local), unit_model.scope.clone(), Vec::new());
        let typer = Arc::new(typer::KotlinTyper::new(base, &scopes).run(&unit_model));
        self.typed.lock().unwrap_or_else(PoisonError::into_inner).insert(id, Arc::clone(&typer));
        typer
    }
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
        let Some(tree) = project.trees.get(unit.path()) else { return Arc::new(UnitTypeFacts::default()) };
        if spans.is_empty() || kinds.is_empty() {
            return Arc::new(UnitTypeFacts::default());
        }
        let typer = self.typed(project, unit, tree);
        log::debug!("event=native-type-facts language=kotlin spans={}", spans.len());
        Arc::new(FactTable { typer: &typer, class_declaration_types: false, members: RefCell::default() }.answer(spans, kinds))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let parsed = |language: AnalysisLanguage, frontend: &Arc<dyn LanguageFrontend>| -> BTreeMap<String, SyntaxNode> {
            project.units.iter().filter(|unit| unit.language() == language).map(|unit| (unit.path().to_owned(), frontend.parse(unit).tree)).collect()
        };
        let java_trees = parsed(AnalysisLanguage::Java, &self.java);
        Some(Arc::new(self.of_roots(parsed(AnalysisLanguage::Kotlin, &project.frontend), &java_trees, &super::in_default_roots)))
    }
}
