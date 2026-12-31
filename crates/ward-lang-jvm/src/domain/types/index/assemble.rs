//! Joins the entries of the files into the classes of the project: what depends on other files, the
//! annotations of a package and which file wins a name, is applied here and never stored.
use super::digest::sha256;
use super::Dialect;
use super::entry::{FileEntry, StoredClass};
use crate::domain::types::classes::{Classes, JvmLibrary};
use crate::domain::types::model::JvmClass;
use crate::domain::types::opaque::{Declaration, Declarations};
use crate::domain::types::source;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::sync::Arc;
use ward_analysis_api::domain::types::{DeclaredCallable, ProjectCallables};

/// The annotations of the `package-info` units, by source root and package name: javac compiles
/// the `src/test/java` classes of a package with the `package-info` of that source set, not with
/// the one of `src/main/java`.
pub(in crate::domain::types) type Packages = HashMap<(String, String), Vec<String>>;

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

/// The annotations of the package `package` for the file at `path`.
pub(in crate::domain::types) fn package_of(packages: &Packages, path: &str, package: &str) -> Vec<String> {
    packages.get(&(source_root(path, package), package.to_owned())).cloned().unwrap_or_default()
}

/// The annotations of the packages among `files`, which are in path order.
fn package_scopes(files: &[(&str, Dialect, &FileEntry)]) -> Packages {
    files
        .iter()
        .filter_map(|(path, _, entry)| entry.package.as_ref().map(|package| (path, package)))
        .filter(|(_, package)| !package.annotations.is_empty())
        .map(|(path, package)| ((source_root(path, &package.name), package.name.clone()), package.annotations.clone()))
        .collect()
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

/// The class of a name that won, with the digest of how its file reads and what its package adds.
struct Winner {
    rank: SourceRank,
    class: Arc<JvmClass>,
    digest: String,
    added: Vec<String>,
}

/// The classes of the project's files `files`, Java before Kotlin and each in path order, which see
/// each other as 0.12.x `JvmClasses` read both from the source roots. When two files declare one
/// name, the class of the file 0.12.x's `ProjectJvmSources` would have read wins:
/// `<root>/<package>/<TopLevel>.java`, then the `.kt` in the same root, roots in path order; then the
/// first other file by path.
fn project_classes(library: &Arc<dyn JvmLibrary>, files: &[(&str, Dialect, &FileEntry)], packages: &Packages, callables: &[DeclaredCallable]) -> (Classes, Declarations) {
    let mut found: BTreeMap<String, Winner> = BTreeMap::new();
    for (path, dialect, entry) in files {
        for stored in &entry.classes {
            let rank = source_rank(path, &stored.class.name);
            if found.get(&stored.class.name).is_none_or(|known| rank < known.rank) {
                let annotations = match dialect {
                    Dialect::Java => package_of(packages, path, stored.class.package()),
                    Dialect::Kotlin => Vec::new(),
                };
                found.insert(stored.class.name.clone(), winner(rank, stored, &annotations));
            }
        }
    }
    let declared: Vec<&Declaration> = files.iter().flat_map(|(.., entry)| &entry.declarations).collect();
    let digest = digest(library.digest(), &found, &declared, callables);
    let declarations = Declarations::new(declared.into_iter(), found.keys().map(String::as_str));
    let classes = found.into_iter().map(|(name, winner)| (name, winner.class)).collect();
    (Classes::new(Arc::clone(library), classes, digest), declarations)
}

/// The winner for the class `stored`, with the annotations `annotations` of its package; only a Java
/// file has a package that adds any.
fn winner(rank: SourceRank, stored: &StoredClass, annotations: &[String]) -> Winner {
    let added = source::package_scopes_added(&stored.class, annotations);
    let class = if added.is_empty() {
        Arc::clone(&stored.class)
    } else {
        Arc::new(source::with_package_scopes(&stored.class, annotations))
    };
    Winner { rank, class, digest: stored.digest.clone(), added }
}

/// The classes of the project's files `files`, Java before Kotlin and each in path order, the
/// annotations of their packages, what their declarations say of the text of objects and what the
/// files declare for calls.
pub(super) fn project(library: &Arc<dyn JvmLibrary>, files: &[(&str, Dialect, &FileEntry)]) -> (Classes, Packages, Declarations, ProjectCallables) {
    let packages = package_scopes(files);
    let callables: Vec<DeclaredCallable> = files.iter().flat_map(|(_, _, entry)| entry.callables.iter().cloned()).collect();
    let (classes, declarations) = project_classes(library, files, &packages, &callables);
    (classes, packages, declarations, ProjectCallables::new(callables))
}

/// The digest of the project classes, from the digests of the classes as their files read them and
/// what their packages add to them, of the declarations that the classes do not show, of what the
/// files declare for calls, and of what the library is read from.
fn digest(library: u64, found: &BTreeMap<String, Winner>, declared: &[&Declaration], callables: &[DeclaredCallable]) -> String {
    let mut text = format!("{library}\n");
    for (name, winner) in found {
        // Writing to a String cannot fail.
        let _ = writeln!(text, "{name:?} {} {:?}", winner.digest, winner.added);
    }
    for declaration in declared.iter().filter(|declaration| declaration.is_news()) {
        let _ = writeln!(text, "{declaration:?}");
    }
    let _ = writeln!(text, "{callables:?}");
    sha256(&text)
}
