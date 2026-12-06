//! The type facts of Java files, as `JavaTypeFacts` gives them with no compiler and no process: a
//! unit is parsed, its names are resolved, and the classes of the project's sources and of the
//! libraries and the JDK (read from class files through the [`JvmLibrary`] port) give the types.
//! A fact it cannot determine is left out.
mod assign;
mod classes;
mod classfile;
mod facts;
mod hierarchy;
mod infer;
mod jtype;
mod kotlin;
mod literals;
mod members;
mod model;
mod modifiers;
mod overload;
mod refs;
mod scope;
mod signature;
mod source;
mod syntax;
mod typer;
mod written;

pub use classes::JvmLibrary;
pub use kotlin::KotlinTypeFacts;

use classes::Classes;
use facts::FactTable;
use model::JvmClass;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};
use typer::Typer;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{ProjectContext, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

type Typed = Arc<Typer>;

/// The Java type facts: none until [`TypeFacts::for_project`] gives the project.
pub struct JavaTypeFacts {
    library: Arc<dyn JvmLibrary>,
    project: Option<Project>,
    typed: Mutex<HashMap<(String, u64), Typed>>,
}

struct Project {
    classes: Classes,
    trees: BTreeMap<String, SyntaxNode>,
    packages: HashMap<String, Vec<String>>,
}

impl JavaTypeFacts {
    /// The facts over a library; they know no file yet.
    #[must_use]
    pub fn new(library: Arc<dyn JvmLibrary>) -> Self {
        Self { library, project: None, typed: Mutex::new(HashMap::new()) }
    }

    /// The facts of the files `trees` by path, over `library`.
    #[must_use]
    pub fn of(library: Arc<dyn JvmLibrary>, trees: BTreeMap<String, SyntaxNode>) -> Self {
        let packages = package_scopes(&trees);
        let classes = project_classes(&library, &trees, &packages);
        Self { library, project: Some(Project { classes, trees, packages }), typed: Mutex::new(HashMap::new()) }
    }

    fn typed(&self, project: &Project, unit: &SourceUnit, tree: &SyntaxNode) -> Typed {
        let mut hasher = DefaultHasher::new();
        unit.text().hash(&mut hasher);
        let id = (unit.path().to_owned(), hasher.finish());
        if let Some(known) = self.typed.lock().unwrap_or_else(PoisonError::into_inner).get(&id) {
            return Arc::clone(known);
        }
        let own: HashSet<String> = source::declared_names(tree).into_iter().collect();
        let exists = |name: &str| own.contains(name) || project.classes.exists(name);
        let model = source::read_unit(tree, &exists);
        let package = model.scope.package().to_owned();
        let annotations = project.packages.get(&package).cloned().unwrap_or_default();
        let local = model.declared().into_iter().map(|(name, class)| (name, Arc::new(source::with_package_scopes(&class, &annotations)))).collect();
        let mut typer = Typer::new(project.classes.with_local(local), model.scope.clone(), annotations);
        typer.run(&model);
        let typer = Arc::new(typer);
        self.typed.lock().unwrap_or_else(PoisonError::into_inner).insert(id, Arc::clone(&typer));
        typer
    }
}

/// The annotations of the `package-info` units, by package name.
fn package_scopes(trees: &BTreeMap<String, SyntaxNode>) -> HashMap<String, Vec<String>> {
    trees
        .iter()
        .filter(|(path, _)| path.ends_with("package-info.java"))
        .map(|(_, tree)| (scope::Imports::of(tree).package, source::package_annotations(tree)))
        .filter(|(_, annotations)| !annotations.is_empty())
        .collect()
}

fn project_classes(library: &Arc<dyn JvmLibrary>, trees: &BTreeMap<String, SyntaxNode>, packages: &HashMap<String, Vec<String>>) -> Classes {
    let names: HashSet<String> = java_names(trees);
    let exists = |name: &str| names.contains(name) || library.exists(name);
    Classes::new(Arc::clone(library), declared_classes(trees, packages, &exists))
}

/// The binary names of the classes the Java files `trees` declare.
fn java_names(trees: &BTreeMap<String, SyntaxNode>) -> HashSet<String> {
    trees.values().flat_map(source::declared_names).collect()
}

/// The classes the Java files `trees` declare, by binary name, where a name `exists` when a class
/// of that name is known.
fn declared_classes(trees: &BTreeMap<String, SyntaxNode>, packages: &HashMap<String, Vec<String>>, exists: &dyn Fn(&str) -> bool) -> HashMap<String, Arc<JvmClass>> {
    let mut declared: HashMap<String, Arc<JvmClass>> = HashMap::new();
    for tree in trees.values() {
        for (name, class) in source::read_unit(tree, exists).declared() {
            let annotations = packages.get(class.package()).map(Vec::as_slice).unwrap_or_default();
            declared.insert(name, Arc::new(source::with_package_scopes(&class, annotations)));
        }
    }
    declared
}

/// The classes of the Java files `trees`, for the units of another JVM language.
fn java_classes(trees: &BTreeMap<String, SyntaxNode>, exists: &dyn Fn(&str) -> bool) -> HashMap<String, Arc<JvmClass>> {
    declared_classes(trees, &package_scopes(trees), exists)
}

impl TypeFacts for JavaTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = &self.project else { return Arc::new(UnitTypeFacts::default()) };
        let Some(tree) = project.trees.get(unit.path()) else { return Arc::new(UnitTypeFacts::default()) };
        if spans.is_empty() || kinds.is_empty() {
            return Arc::new(UnitTypeFacts::default());
        }
        let typer = self.typed(project, unit, tree);
        Arc::new(FactTable { typer: &typer, class_declaration_types: true }.answer(spans, kinds))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let trees: BTreeMap<String, SyntaxNode> = project
            .units
            .iter()
            .filter(|unit| unit.language() == AnalysisLanguage::Java)
            .map(|unit| (unit.path().to_owned(), project.frontend.parse(unit).tree))
            .collect();
        Some(Arc::new(Self::of(Arc::clone(&self.library), trees)))
    }

    fn project_digest(&self) -> String {
        let Some(project) = &self.project else { return String::new() };
        let mut hasher = DefaultHasher::new();
        project.classes.project_names().hash(&mut hasher);
        format!("{:x}", hasher.finish())
    }
}
