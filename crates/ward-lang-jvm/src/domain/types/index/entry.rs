//! What is kept of one file for the other files that read it: the names it declares, the classes it
//! declares, the annotations of its package, and every question reading the classes asked about the
//! rest of the world.
//!
//! Reading the classes is a function of the tree and of the answers of `exists`: with the same tree
//! the first question is the same, with the same answer so is the next one, and so on to the result.
//! So an entry whose recorded answers all hold now is what reading the file now would give.
use super::digest::sha256;
use super::Dialect;
use crate::domain::types::model::JvmClass;
use crate::domain::types::opaque::{self, Declaration};
use crate::domain::types::scope::Exists;
use crate::domain::types::{kotlin, scope, source};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::DeclaredCallable;

/// The entry of one file.
#[derive(Debug, Clone)]
pub(super) struct FileEntry {
    /// The names the file declares, which tell the other files what exists.
    pub names: Vec<String>,
    /// The classes it declares, by name, without what its package adds.
    pub classes: Vec<StoredClass>,
    /// Every class it declares, also a local or an anonymous one, as far as its text goes.
    pub declarations: Vec<Declaration>,
    /// The package of a `package-info.java` and its annotations.
    pub package: Option<PackageInfo>,
    /// The functions and constructors of a Kotlin file that other files can call.
    pub callables: Vec<DeclaredCallable>,
    /// The names a Kotlin file writes, which say what callables of other files it can ask for.
    pub written: Vec<String>,
    /// The distinct questions reading the classes asked, with their answers, in the order first asked.
    pub asked: Vec<(String, bool)>,
}

/// A declared class and the digest of how it reads.
#[derive(Debug, Clone)]
pub(super) struct StoredClass {
    pub class: Arc<JvmClass>,
    pub digest: String,
}

/// The package of a `package-info.java`.
#[derive(Debug, Clone)]
pub(super) struct PackageInfo {
    pub name: String,
    pub annotations: Vec<String>,
}

impl StoredClass {
    fn new(class: Arc<JvmClass>) -> Self {
        let digest = sha256(&format!("{class:?}"));
        Self { class, digest }
    }
}

/// The names the unit `tree` declares.
pub(super) fn declared_names(dialect: Dialect, tree: &SyntaxNode) -> Vec<String> {
    match dialect {
        Dialect::Java => source::declared_names(tree),
        Dialect::Kotlin => kotlin::declared_names(tree),
    }
}

/// The entry of the file at `path` with the tree `tree`, which declares `names`; `exists` tells what
/// classes the rest of the world has.
pub(super) fn read(dialect: Dialect, path: &str, tree: &SyntaxNode, names: Vec<String>, exists: Exists<'_>) -> FileEntry {
    let asked = RefCell::new((HashSet::new(), Vec::new()));
    let recording = |name: &str| {
        let answer = exists(name);
        let (seen, questions) = &mut *asked.borrow_mut();
        if !seen.contains(name) {
            seen.insert(name.to_owned());
            questions.push((name.to_owned(), answer));
        }
        answer
    };
    let classes = declared_classes(dialect, tree, &recording);
    let package = package_info(dialect, path, tree);
    let asked = asked.into_inner().1;
    let callables = if dialect == Dialect::Kotlin { kotlin::signatures::declared_callables(tree) } else { Vec::new() };
    let written = if dialect == Dialect::Kotlin { kotlin::signatures::written_names(tree) } else { Vec::new() };
    let declarations = match dialect {
        Dialect::Java => opaque::java_declarations(tree),
        Dialect::Kotlin => opaque::kotlin_declarations(tree),
    };
    FileEntry { names, classes: classes.into_values().map(StoredClass::new).collect(), declarations, package, callables, written, asked }
}

fn declared_classes(dialect: Dialect, tree: &SyntaxNode, exists: Exists<'_>) -> BTreeMap<String, Arc<JvmClass>> {
    match dialect {
        Dialect::Java => source::read_unit(tree, exists).declared().into_iter().collect(),
        Dialect::Kotlin => kotlin::declared_classes(tree, exists).into_iter().map(|(name, class)| (name, Arc::new(class))).collect(),
    }
}

fn package_info(dialect: Dialect, path: &str, tree: &SyntaxNode) -> Option<PackageInfo> {
    (dialect == Dialect::Java && path.ends_with("package-info.java"))
        .then(|| PackageInfo { name: scope::Imports::of(tree).package, annotations: source::package_annotations(tree) })
}
