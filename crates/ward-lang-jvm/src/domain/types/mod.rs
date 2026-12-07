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
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};
use typer::Typer;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

type Typed = Arc<Typer>;

/// The Java type facts: none until [`TypeFacts::for_project`] gives the project.
pub struct JavaTypeFacts {
    library: Arc<dyn JvmLibrary>,
    kotlin: Arc<dyn LanguageFrontend>,
    project: Option<Project>,
    typed: Mutex<HashMap<(String, u64), Typed>>,
}

struct Project {
    classes: Classes,
    trees: BTreeMap<String, SyntaxNode>,
    packages: HashMap<String, Vec<String>>,
}

impl JavaTypeFacts {
    /// The facts over a library, which parse the project's Kotlin files with `kotlin`; they know
    /// no file yet.
    #[must_use]
    pub fn new(library: Arc<dyn JvmLibrary>, kotlin: Arc<dyn LanguageFrontend>) -> Self {
        Self { library, kotlin, project: None, typed: Mutex::new(HashMap::new()) }
    }

    /// The facts of the Java files `trees` by path, which also see the classes of the Kotlin
    /// files `kotlin_trees`, over the library.
    #[must_use]
    pub fn of(&self, trees: BTreeMap<String, SyntaxNode>, kotlin_trees: &BTreeMap<String, SyntaxNode>) -> Self {
        self.of_roots(trees, kotlin_trees, &|_| true)
    }

    /// As [`Self::of`], where only the files `in_roots` accepts are looked up by class name.
    #[must_use]
    pub fn of_roots(&self, trees: BTreeMap<String, SyntaxNode>, kotlin_trees: &BTreeMap<String, SyntaxNode>, in_roots: &dyn Fn(&str) -> bool) -> Self {
        let packages = package_scopes(&trees);
        let classes = project_classes(&self.library, &trees, kotlin_trees, (&packages, in_roots));
        let project = Some(Project { classes, trees, packages });
        Self { library: Arc::clone(&self.library), kotlin: Arc::clone(&self.kotlin), project, typed: Mutex::new(HashMap::new()) }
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

/// The default source roots of the project root: 0.12.x looked classes up by name only there, so
/// the sources of another module are not seen. shortcut: a `sourceDirectory` of the root build file
/// is not read; read it when a single-module project sets one.
const DEFAULT_ROOTS: [&str; 4] = ["src/main/java/", "src/test/java/", "src/main/kotlin/", "src/test/kotlin/"];

fn in_default_roots(path: &str) -> bool {
    DEFAULT_ROOTS.iter().any(|root| path.starts_with(root))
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

/// The classes of the project's Java files `java` and Kotlin files `kotlin`, which see each other
/// as 0.12.x `JvmClasses` read both from the source roots; `packages` are the annotations of the
/// Java `package-info` units. When two files declare one name, the class of the file 0.12.x's
/// `ProjectJvmSources` would have read wins: `<root>/<package>/<TopLevel>.java`, then the `.kt`
/// in the same root, roots in path order; then the first other file by path.
fn project_classes(
    library: &Arc<dyn JvmLibrary>,
    java: &BTreeMap<String, SyntaxNode>,
    kotlin: &BTreeMap<String, SyntaxNode>,
    (packages, in_roots): (&HashMap<String, Vec<String>>, &dyn Fn(&str) -> bool),
) -> Classes {
    let java: BTreeMap<&String, &SyntaxNode> = java.iter().filter(|(path, _)| in_roots(path)).collect();
    let kotlin: BTreeMap<&String, &SyntaxNode> = kotlin.iter().filter(|(path, _)| in_roots(path)).collect();
    let names: HashSet<String> = java.values().copied().flat_map(source::declared_names).chain(kotlin.values().copied().flat_map(kotlin::declared_names)).collect();
    let exists = |name: &str| names.contains(name) || library.exists(name);
    let mut found: HashMap<String, (SourceRank, Arc<JvmClass>)> = HashMap::new();
    let mut add = |path: &str, name: String, class: Arc<JvmClass>| {
        let rank = source_rank(path, &name);
        if found.get(&name).is_none_or(|(known, _)| rank < *known) {
            found.insert(name, (rank, class));
        }
    };
    for (path, tree) in java {
        for (name, class) in source::read_unit(tree, &exists).declared() {
            let annotations = packages.get(class.package()).map(Vec::as_slice).unwrap_or_default();
            add(path, name, Arc::new(source::with_package_scopes(&class, annotations)));
        }
    }
    for (path, tree) in kotlin {
        for (name, class) in kotlin::declared_classes(tree, &exists) {
            add(path, name, Arc::new(class));
        }
    }
    Classes::new(Arc::clone(library), found.into_iter().map(|(name, (_, class))| (name, class)).collect())
}

/// How early 0.12.x's `ProjectJvmSources` reads the file at a path for a class: a file at the
/// class's layout path sorts by its root and then `.java` before `.kt`; any other file after them,
/// by path.
type SourceRank = (bool, String, u8);

fn source_rank(path: &str, name: &str) -> SourceRank {
    let top = name.split('$').next().unwrap_or(name).replace('.', "/");
    for (suffix, order) in [(".java", 0), (".kt", 1)] {
        let root = path.strip_suffix(suffix).and_then(|stem| stem.strip_suffix(top.as_str()));
        if let Some(root) = root.filter(|root| root.is_empty() || root.ends_with('/')) {
            return (false, root.to_owned(), order);
        }
    }
    (true, path.to_owned(), 0)
}

impl TypeFacts for JavaTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = &self.project else { return Arc::new(UnitTypeFacts::default()) };
        let Some(tree) = project.trees.get(unit.path()) else { return Arc::new(UnitTypeFacts::default()) };
        if spans.is_empty() || kinds.is_empty() {
            return Arc::new(UnitTypeFacts::default());
        }
        let typer = self.typed(project, unit, tree);
        Arc::new(FactTable { typer: &typer, class_declaration_types: true, members: RefCell::default() }.answer(spans, kinds))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let parsed = |language: AnalysisLanguage, frontend: &Arc<dyn LanguageFrontend>| -> BTreeMap<String, SyntaxNode> {
            project.units.iter().filter(|unit| unit.language() == language).map(|unit| (unit.path().to_owned(), frontend.parse(unit).tree)).collect()
        };
        let kotlin_trees = parsed(AnalysisLanguage::Kotlin, &self.kotlin);
        Some(Arc::new(self.of_roots(parsed(AnalysisLanguage::Java, &project.frontend), &kotlin_trees, &in_default_roots)))
    }

    fn project_digest(&self) -> String {
        let Some(project) = &self.project else { return String::new() };
        let mut hasher = DefaultHasher::new();
        project.classes.project_names().hash(&mut hasher);
        format!("{:x}", hasher.finish())
    }
}
