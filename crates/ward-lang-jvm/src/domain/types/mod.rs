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
mod hierarchy;
mod infer;
pub(crate) mod jtype;
pub(crate) mod kotlin;
mod literals;
pub(crate) mod members;
mod model;
mod own_data;
mod modifiers;
mod overload;
mod refs;
mod scope;
mod signature;
mod source;
pub(crate) mod syntax;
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
    packages: Packages,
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
        let packages = package_scopes(&trees);
        let classes = project_classes(&self.library, &trees, kotlin_trees, &packages);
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
        let annotations = package_of(&project.packages, unit.path(), &package);
        let local = model.declared().into_iter().map(|(name, class)| (name, Arc::new(source::with_package_scopes(&class, &annotations)))).collect();
        let mut typer = Typer::new(project.classes.with_local(local), model.scope.clone(), annotations);
        typer.run(&model);
        let typer = Arc::new(typer);
        self.typed.lock().unwrap_or_else(PoisonError::into_inner).insert(id, Arc::clone(&typer));
        typer
    }
}

/// The annotations of the `package-info` units, by source root and package name: javac compiles
/// the `src/test/java` classes of a package with the `package-info` of that source set, not with
/// the one of `src/main/java`.
type Packages = HashMap<(String, String), Vec<String>>;

fn package_scopes(trees: &BTreeMap<String, SyntaxNode>) -> Packages {
    trees
        .iter()
        .filter(|(path, _)| path.ends_with("package-info.java"))
        .map(|(path, tree)| {
            let package = scope::Imports::of(tree).package;
            ((source_root(path, &package), package), source::package_annotations(tree))
        })
        .filter(|(_, annotations)| !annotations.is_empty())
        .collect()
}

/// The directory that holds the package directories of the file at `path`, such as
/// `m/src/test/java`; the whole directory of the file when it does not follow the package layout.
fn source_root(path: &str, package: &str) -> String {
    let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let layout = package.replace('.', "/");
    match dir.strip_suffix(layout.as_str()) {
        Some(root) if root.is_empty() || root.ends_with('/') => root.trim_end_matches('/').to_owned(),
        _ => dir.to_owned(),
    }
}

fn package_of(packages: &Packages, path: &str, package: &str) -> Vec<String> {
    packages.get(&(source_root(path, package), package.to_owned())).cloned().unwrap_or_default()
}

/// The classes of the project's Java files `java` and Kotlin files `kotlin`, which see each other
/// as 0.12.x `JvmClasses` read both from the source roots; `packages` are the annotations of the
/// Java `package-info` units. When two files declare one name, the class of the file 0.12.x's
/// `ProjectJvmSources` would have read wins: `<root>/<package>/<TopLevel>.java`, then the `.kt`
/// in the same root, roots in path order; then the first other file by path.
fn project_classes(library: &Arc<dyn JvmLibrary>, java: &BTreeMap<String, SyntaxNode>, kotlin: &BTreeMap<String, SyntaxNode>, packages: &Packages) -> Classes {
    let names: HashSet<String> = java.values().flat_map(source::declared_names).chain(kotlin.values().flat_map(kotlin::declared_names)).collect();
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
            let annotations = package_of(packages, path, class.package());
            add(path, name, Arc::new(source::with_package_scopes(&class, &annotations)));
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

/// The tree of `unit` when facts are asked for some spans and kinds of it.
fn asked_tree<'a>(trees: &'a BTreeMap<String, SyntaxNode>, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Option<&'a SyntaxNode> {
    if spans.is_empty() || kinds.is_empty() {
        return None;
    }
    trees.get(unit.path())
}

/// The trees of the project's units written in `language`, parsed by `frontend`.
fn parsed_trees(project: &ProjectContext, language: AnalysisLanguage, frontend: &Arc<dyn LanguageFrontend>) -> BTreeMap<String, SyntaxNode> {
    project.units.iter().filter(|unit| unit.language() == language).map(|unit| (unit.path().to_owned(), frontend.parse(unit).tree)).collect()
}

impl TypeFacts for JavaTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = &self.project else { return Arc::new(UnitTypeFacts::default()) };
        let Some(tree) = asked_tree(&project.trees, unit, spans, kinds) else { return Arc::new(UnitTypeFacts::default()) };
        let typer = self.typed(project, unit, tree);
        Arc::new(FactTable { typer: &typer, class_declaration_types: true, members: RefCell::default(), generic_members: RefCell::default() }.answer(spans, kinds))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let parsed = |language: AnalysisLanguage, frontend: &Arc<dyn LanguageFrontend>| parsed_trees(project, language, frontend);
        let kotlin_trees = parsed(AnalysisLanguage::Kotlin, &self.kotlin);
        Some(Arc::new(self.of(parsed(AnalysisLanguage::Java, &project.frontend), &kotlin_trees)))
    }

    fn project_digest(&self) -> String {
        self.project.as_ref().map(|project| project.classes.project_digest()).unwrap_or_default()
    }
}
