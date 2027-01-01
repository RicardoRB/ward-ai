//! The index of a project's Java and Kotlin files: what each declares, read from the cache of the
//! run for a file whose text it knows and from its tree for the others, which are parsed on the
//! threads of the run (#1406). Java and Kotlin facts share one index, so a file is parsed at most once.
mod assemble;
mod codec;
mod digest;
mod entry;
mod load;
#[cfg(test)]
pub(crate) mod probe;
mod wire;

use digest::sha256;
use super::classes::{Classes, JvmLibrary};
use assemble::Packages;
pub(super) use assemble::package_of;
use entry::FileEntry;
use load::Loader;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext};
use ward_analysis_api::domain::types::ProjectCallables;

/// Which of the two languages of the index a file is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    Java,
    Kotlin,
}

impl Dialect {
    fn of(language: AnalysisLanguage) -> Option<Self> {
        [(AnalysisLanguage::Java, Self::Java), (AnalysisLanguage::Kotlin, Self::Kotlin)].into_iter().find(|(known, _)| *known == language).map(|(_, dialect)| dialect)
    }
}

/// The frontends that parse the two languages.
#[derive(Clone, Copy)]
struct Frontends<'a> {
    java: &'a Arc<dyn LanguageFrontend>,
    kotlin: &'a Arc<dyn LanguageFrontend>,
}

impl Frontends<'_> {
    fn of(&self, dialect: Dialect) -> &Arc<dyn LanguageFrontend> {
        match dialect {
            Dialect::Java => self.java,
            Dialect::Kotlin => self.kotlin,
        }
    }
}

/// A file of the index: its language, the digest of the text it was read from, and its tree when
/// the index had to parse it and its facts have not been asked yet.
struct Source {
    dialect: Dialect,
    /// None for a file that was given as a tree.
    text: Option<String>,
    tree: Mutex<Option<SyntaxNode>>,
    /// The names a Kotlin file writes; none for a Java file.
    written: Arc<BTreeSet<String>>,
}

/// What the Java and Kotlin files of a project declare, for the facts of both languages.
pub struct ProjectIndex {
    pub(super) classes: Classes,
    pub(super) packages: Packages,
    pub(super) callables: Arc<ProjectCallables>,
    /// The digest of the callables of each name, for the key of each file that writes the name.
    callable_digests: HashMap<String, String>,
    pub(super) opaque: BTreeSet<String>,
    sources: BTreeMap<String, Source>,
}

/// A file of the index to read facts from.
pub(super) struct Indexed<'a> {
    tree: &'a Mutex<Option<SyntaxNode>>,
    text: Option<&'a str>,
}

impl Indexed<'_> {
    /// Reads the tree of `unit`: `given` by the caller, else the one the index kept, else what
    /// `frontend` parses; none when the text of `unit` is not the text the index read.
    ///
    /// A run types a file once, keeping what it typed while the rules of the file ask, so the kept
    /// tree is taken and freed after `read`, or at once when the caller gives its own, which is the
    /// same tree; a later call without one would parse the same text again. Files given as trees have
    /// no frontend and keep theirs.
    ///
    /// The one caller of the facts in a run asks about the units the index was built from, so the
    /// texts differ only for a unit nobody indexed, about which nothing is known.
    pub(super) fn with_tree<R>(&self, unit: &SourceUnit, frontend: Option<&Arc<dyn LanguageFrontend>>, given: Option<&SyntaxNode>, read: impl FnOnce(&SyntaxNode) -> R) -> Option<R> {
        if self.text.is_some_and(|text| text != sha256(unit.text())) {
            return None;
        }
        let mut kept = self.tree.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(frontend) = frontend else { return kept.as_ref().map(read) };
        let taken = kept.take();
        drop(kept);
        Some(match given {
            Some(tree) => {
                drop(taken);
                read(tree)
            }
            None => read(&taken.unwrap_or_else(|| frontend.parse(unit).tree)),
        })
    }
}

impl ProjectIndex {
    /// The file of the language `dialect` at `path`, when the project has one.
    pub(super) fn file(&self, path: &str, dialect: Dialect) -> Option<Indexed<'_>> {
        let source = self.sources.get(path).filter(|source| source.dialect == dialect)?;
        Some(Indexed { tree: &source.tree, text: source.text.as_deref() })
    }

    /// The index of files given as trees by path: the files of the language `own`, whose trees it
    /// keeps, and those of the other language `others`, which it only reads.
    pub(super) fn of_trees(library: &Arc<dyn JvmLibrary>, own: Dialect, trees: BTreeMap<String, SyntaxNode>, others: &BTreeMap<String, SyntaxNode>) -> Self {
        let other = match own {
            Dialect::Java => Dialect::Kotlin,
            Dialect::Kotlin => Dialect::Java,
        };
        let mut all: Vec<(Dialect, &str, &SyntaxNode)> = trees.iter().map(|(path, tree)| (own, path.as_str(), tree)).collect();
        all.extend(others.iter().map(|(path, tree)| (other, path.as_str(), tree)));
        all.sort_by_key(|(dialect, path, _)| (*dialect == Dialect::Kotlin, *path));
        let names: Vec<Vec<String>> = all.iter().map(|(dialect, _, tree)| entry::declared_names(*dialect, tree)).collect();
        let known: HashSet<String> = names.iter().flatten().cloned().collect();
        let exists = |name: &str| known.contains(name) || library.exists(name);
        let read: Vec<(Dialect, &str, FileEntry)> =
            all.into_iter().zip(names).map(|((dialect, path, tree), names)| (dialect, path, entry::read(dialect, path, tree, names, &exists))).collect();
        let files: Vec<(&str, Dialect, &FileEntry)> = read.iter().map(|(dialect, path, entry)| (*path, *dialect, entry)).collect();
        let mut written: HashMap<String, BTreeSet<String>> =
            read.iter().map(|(_, path, entry)| ((*path).to_owned(), entry.written.iter().cloned().collect())).collect();
        let (classes, packages, opaque, callables) = assemble::project(library, &files);
        let sources = trees.into_iter().map(|(path, tree)| {
            let written = Arc::new(written.remove(&path).unwrap_or_default());
            (path, Source { dialect: own, text: None, tree: Mutex::new(Some(tree)), written })
        });
        let sources = sources.collect();
        let callable_digests = assemble::callable_digests(&callables);
        Self { classes, packages, callables: Arc::new(ProjectCallables::new(callables)), callable_digests, opaque, sources }
    }

    /// The index of the files `read`, Java before Kotlin and each in path order.
    fn assemble(library: &Arc<dyn JvmLibrary>, read: Vec<(String, Source, FileEntry)>) -> Self {
        let files: Vec<(&str, Dialect, &FileEntry)> = read.iter().map(|(path, source, entry)| (path.as_str(), source.dialect, entry)).collect();
        let (classes, packages, opaque, callables) = assemble::project(library, &files);
        let sources = read.into_iter().map(|(path, source, _)| (path, source)).collect();
        let callable_digests = assemble::callable_digests(&callables);
        Self { classes, packages, callables: Arc::new(ProjectCallables::new(callables)), callable_digests, opaque, sources }
    }

    /// The names that the file at `path` writes.
    pub(super) fn written_by(&self, path: &str) -> Arc<BTreeSet<String>> {
        self.sources.get(path).map(|source| Arc::clone(&source.written)).unwrap_or_default()
    }

    /// What the file at `path` can ask of the callables of the project: those of the names it
    /// writes. Empty when there are none.
    pub(super) fn callables_digest(&self, path: &str) -> String {
        let written = self.written_by(path);
        let parts: Vec<String> = written.iter().filter_map(|name| self.callable_digests.get(name).map(|digest| format!("{name} {digest}"))).collect();
        if parts.is_empty() { String::new() } else { sha256(&parts.join("\n")) }
    }

    /// The digest of the project classes, as the facts of both languages give it.
    #[must_use]
    pub fn digest(&self) -> String {
        self.classes.project_digest()
    }
}

/// The index of the last project asked for, which the Java and the Kotlin facts of a run share over
/// one library.
pub struct JvmIndex {
    library: Arc<dyn JvmLibrary>,
    /// The engine release that names the build, which the key of a stored entry holds.
    release: String,
    /// The digest of the files of the last index, and the index while some facts hold it.
    last: Mutex<Option<(String, Weak<ProjectIndex>)>>,
}

impl JvmIndex {
    /// The index over `library` for the engine release `release`, which knows no project yet.
    #[must_use]
    pub fn new(library: Arc<dyn JvmLibrary>, release: impl Into<String>) -> Self {
        Self { library, release: release.into(), last: Mutex::new(None) }
    }

    pub(super) fn library(&self) -> &Arc<dyn JvmLibrary> {
        &self.library
    }

    /// The index of the Java and Kotlin files of `project`, which `java` and `kotlin` parse; the one
    /// of the last call when the files are the same.
    #[must_use]
    pub fn of_project(&self, project: &ProjectContext, java: &Arc<dyn LanguageFrontend>, kotlin: &Arc<dyn LanguageFrontend>) -> Arc<ProjectIndex> {
        let files = load::files(project);
        let key = load::key_of(&files);
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(index) = last.as_ref().filter(|(known, _)| *known == key).and_then(|(_, index)| index.upgrade()) {
            return index;
        }
        let loader = Loader::new(project, &self.library, Frontends { java, kotlin }, &self.release);
        let read = loader.read(project, &files);
        let index = Arc::new(ProjectIndex::assemble(&self.library, read));
        *last = Some((key, Arc::downgrade(&index)));
        index
    }
}
