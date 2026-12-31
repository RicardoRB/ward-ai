//! Reads the entries of the files of a project in two steps: the names of every file, which tell what
//! exists, then the classes, from the entry when every question it asked has the same answer now.
use super::digest::sha256;
use super::codec::{decode, encode};
use super::entry::{self, FileEntry};
use super::{Dialect, Frontends, Source};
use crate::domain::types::opaque;
use crate::domain::types::classes::JvmLibrary;
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, ProjectContext};

/// The number of the entry format, raised when the encoding or what an entry holds changes.
const FORMAT: &str = "12";

/// A Java or Kotlin file of the project and the digest of its text.
pub(super) struct File<'a> {
    unit: &'a SourceUnit,
    dialect: Dialect,
    text: String,
}

/// What the first step knows of a file: its names, and either its stored entry or its tree.
enum Seen {
    Stored(FileEntry),
    Parsed(Parsed, Vec<String>),
}

/// The tree of a file that was parsed and whether it had no diagnostics.
struct Parsed {
    tree: SyntaxNode,
    clean: bool,
}

impl Seen {
    fn names(&self) -> &[String] {
        match self {
            Self::Stored(entry) => &entry.names,
            Self::Parsed(_, names) => names,
        }
    }
}

/// The Java files of `project` and then its Kotlin files, each in path order; the last unit of a
/// path wins.
pub(super) fn files(project: &ProjectContext) -> Vec<File<'_>> {
    let mut found = BTreeMap::new();
    for unit in &project.units {
        if let Some(dialect) = Dialect::of(unit.language()) {
            found.insert((dialect == Dialect::Kotlin, unit.path()), (unit, dialect));
        }
    }
    found.into_values().map(|(unit, dialect)| File { unit, dialect, text: sha256(unit.text()) }).collect()
}

/// What names the files of a project: their languages, paths and texts.
pub(super) fn key_of(files: &[File<'_>]) -> String {
    let parts: Vec<String> = files.iter().map(|file| format!("{:?}\0{}\0{}", file.dialect, file.unit.path(), file.text)).collect();
    sha256(&parts.join("\0"))
}

/// The key of the entry of `file`: the format, the engine release that read it, and its language,
/// path and text.
fn stored_key(release: &str, file: &File<'_>) -> String {
    sha256(&format!("jvm-classes\0{FORMAT}\0{release}\0{:?}\0{}\0{}", file.dialect, file.unit.path(), file.text))
}

/// What the files of a run are read with.
pub(super) struct Loader<'a> {
    release: &'a str,
    cache: Option<&'a Arc<dyn AnalysisCache>>,
    library: &'a Arc<dyn JvmLibrary>,
    frontends: Frontends<'a>,
}

impl<'a> Loader<'a> {
    pub(super) fn new(project: &'a ProjectContext, library: &'a Arc<dyn JvmLibrary>, frontends: Frontends<'a>, release: &'a str) -> Self {
        Self { release, cache: project.cache.as_ref(), library, frontends }
    }

    fn parse(&self, file: &File<'_>) -> Parsed {
        let parsed = self.frontends.of(file.dialect).parse(file.unit);
        Parsed { clean: parsed.diagnostics.is_empty(), tree: parsed.tree }
    }

    fn see(&self, file: &File<'_>) -> Seen {
        let stored = self.cache.and_then(|cache| cache.read(&stored_key(self.release, file))).and_then(|text| decode(&text));
        match stored {
            Some(entry) => Seen::Stored(entry),
            None => {
                let parsed = self.parse(file);
                let names = entry::declared_names(file.dialect, &parsed.tree);
                Seen::Parsed(parsed, names)
            }
        }
    }

    /// Reads the classes of `file` from its tree and stores the entry of a file with no diagnostics.
    fn classes(&self, file: &File<'_>, parsed: &Parsed, names: &[String], known: &HashSet<&str>) -> FileEntry {
        let exists = |name: &str| known.contains(name) || self.library.exists(name);
        let mut entry = entry::read(file.dialect, file.unit.path(), &parsed.tree, names.to_vec(), &exists);
        if !parsed.clean {
            opaque::distrust(&mut entry.declarations, file.unit.text());
        }
        if let Some(cache) = self.cache.filter(|_| parsed.clean) {
            cache.write(&stored_key(self.release, file), &encode(&entry));
        }
        entry
    }

    /// The entry of `file` for the names `known`: none when the stored one holds, else the one read
    /// now, with the tree when this step parsed it.
    fn settle(&self, file: &File<'_>, seen: &Seen, known: &HashSet<&str>) -> Option<(FileEntry, Option<SyntaxNode>)> {
        match seen {
            Seen::Parsed(parsed, names) => Some((self.classes(file, parsed, names, known), None)),
            Seen::Stored(entry) => {
                let holds = entry.asked.iter().all(|(name, answer)| (known.contains(name.as_str()) || self.library.exists(name)) == *answer);
                if holds {
                    return None;
                }
                let parsed = self.parse(file);
                let entry = self.classes(file, &parsed, &entry.names, known);
                Some((entry, Some(parsed.tree)))
            }
        }
    }

    /// The path, source and entry of every file of `files`.
    pub(super) fn read(&self, project: &ProjectContext, files: &[File<'_>]) -> Vec<(String, Source, FileEntry)> {
        let started = Instant::now();
        let seen = project.limit.map(files, |file| self.see(file));
        let read_ms = started.elapsed().as_millis();
        let known: HashSet<&str> = seen.iter().flat_map(Seen::names).map(String::as_str).collect();
        let pairs: Vec<(&File<'_>, &Seen)> = files.iter().zip(&seen).collect();
        let settled = project.limit.map(&pairs, |(file, seen)| self.settle(file, seen, &known));
        drop(pairs);
        drop(known);
        let parsed = seen.iter().zip(&settled).filter(|(seen, settled)| matches!(seen, Seen::Parsed(..)) || settled.is_some()).count();
        // `entries_ms` is the first step: reading and decoding the entries, and parsing the files with none.
        log::debug!("event=jvm-types files={} parsed={parsed} cached={} entries_ms={read_ms}", files.len(), files.len() - parsed);
        files.iter().zip(seen).zip(settled).filter_map(|((file, seen), settled)| joined(file, seen, settled)).collect()
    }
}

/// The file with what the two steps gave; every file has an entry from one of them.
fn joined(file: &File<'_>, seen: Seen, settled: Option<(FileEntry, Option<SyntaxNode>)>) -> Option<(String, Source, FileEntry)> {
    let (entry, tree) = match (seen, settled) {
        (Seen::Parsed(parsed, _), Some((entry, _))) => (entry, Some(parsed.tree)),
        (Seen::Stored(entry), None) => (entry, None),
        (Seen::Stored(_), Some((entry, tree))) => (entry, tree),
        (Seen::Parsed(..), None) => return None,
    };
    let source = Source { dialect: file.dialect, text: Some(file.text.clone()), tree: Mutex::new(tree), written: Arc::new(entry.written.iter().cloned().collect()) };
    Some((file.unit.path().to_owned(), source, entry))
}
