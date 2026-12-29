//! The stored entry of one file for the preparation that reads other files (#1406): its summary,
//! the graphs other files read of it, the digest of its tree and the type names it extends. A run
//! reads one entry from the cache for each unchanged file instead of parsing it, and builds the
//! entry of any other file. A file that fails to parse or to lower gets no entry, so every run
//! builds it again.
//!
//! The key holds everything the entry is made from: the engine release, the language, the path and
//! the text of the file, and what the project adds to the lowering of its language. The summarizers
//! read nothing but the file.

use super::cache::digest;
use super::file_entry_codec::{decode, encode};
use super::frontend::FrontendSupport;
use super::read_keys::tree_digest;
use super::related::reads_related_trees;
use super::subtypes;
use crate::domain::flow::taint::slim;
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisLanguage, ControlFlowGraph, FileSummary, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, ControlFlowLowering, DependencySupport, FileSummarizer};

/// The number of the entry format, raised when the encoding or what an entry holds changes.
const FORMAT: &str = "4";

/// The values of the mark of a file that was read.
const PARSES: &str = "parsed";
const UNPARSED: &str = "unparsed";

/// What the preparation reads of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FileEntry {
    /// The summary, when the language of the file has a summarizer.
    pub(super) summary: Option<FileSummary>,
    /// The graphs as other files read them (see `slim`), when the language has a lowering.
    pub(super) graphs: Option<Vec<ControlFlowGraph>>,
    /// The digest of the tree, when other files read it.
    pub(super) tree_digest: Option<String>,
    /// The type names that `subtypes` finds in the text.
    pub(super) subtype_names: BTreeSet<String>,
}

/// Where entries are kept, and the engine release that is part of their keys.
#[derive(Clone, Copy)]
pub(super) struct Store<'a> {
    pub(super) cache: &'a dyn AnalysisCache,
    pub(super) release: &'a str,
}

/// What the preparation gets from one file.
#[derive(Default)]
pub(super) struct Loaded {
    /// None when the file does not parse.
    pub(super) entry: Option<FileEntry>,
    /// Whether the file was parsed, rather than its entry read.
    pub(super) parsed: bool,
    /// Whether its entry was written.
    pub(super) stored: bool,
    /// Whether the frontend panicked on it, which the check reports as an error.
    pub(super) panicked: bool,
    /// The tree of a file that the run analyses too and that was parsed here without a diagnostic, so that its rules do
    /// not parse it again.
    pub(super) tree: Option<SyntaxNode>,
    /// Verify mode: the graphs with all their nodes.
    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) full: Option<Vec<ControlFlowGraph>>,
}

/// What reads one file: its frontend, and the summarizer and the lowering of its language.
#[derive(Clone, Copy)]
struct Readers<'a> {
    support: &'a FrontendSupport,
    summarizer: Option<&'a Arc<dyn FileSummarizer>>,
    lowering: Option<&'a Arc<dyn ControlFlowLowering>>,
}

/// Reads the entries of the files of a run.
pub(super) struct Entries<'a> {
    frontends: &'a [FrontendSupport],
    dependencies: &'a [DependencySupport],
    store: Option<Store<'a>>,
    /// What the project adds to the lowering of each language.
    projects: Vec<(AnalysisLanguage, String)>,
}

fn flow_key(release: &str, unit: &SourceUnit, project: &str) -> String {
    let language = format!("{:?}", unit.language());
    digest(&["flow-entry", FORMAT, release, &language, unit.path(), &sha256(unit.text()), project])
}

/// The key of an entry that holds a summary only, which a run without cross-file rules writes.
fn summary_key(release: &str, unit: &SourceUnit) -> String {
    let language = format!("{:?}", unit.language());
    digest(&["summary-entry", FORMAT, release, &language, unit.path(), &sha256(unit.text())])
}

/// The key of the mark of a file that was read: whether its frontend parses it, so no run has to
/// parse it to know. A file that the frontend panics on has none. The parse reads nothing but the
/// file, so what the project adds to the lowering is not in the key.
fn parsed_key(release: &str, unit: &SourceUnit) -> String {
    let language = format!("{:?}", unit.language());
    digest(&["parsed-entry", FORMAT, release, &language, unit.path(), &sha256(unit.text())])
}

impl<'a> Entries<'a> {
    /// Reads and writes the entries in `store`; without one, every file is built.
    pub(super) fn new(frontends: &'a [FrontendSupport], dependencies: &'a [DependencySupport], store: Option<Store<'a>>) -> Self {
        let projects = frontends.iter().map(|support| (support.language(), support.flow().map(|flow| flow.project_digest()).unwrap_or_default())).collect();
        Self { frontends, dependencies, store, projects }
    }

    fn readers(&self, language: AnalysisLanguage) -> Option<Readers<'a>> {
        let support = self.frontends.iter().find(|support| support.language() == language)?;
        let summarizer = self.dependencies.iter().find(|dependency| dependency.language == language).map(|dependency| &dependency.summarizer);
        let lowering = support.flow();
        (summarizer.is_some() || lowering.is_some()).then_some(Readers { support, summarizer, lowering })
    }

    fn flow_key(&self, store: Store, unit: &SourceUnit) -> String {
        let project = self.projects.iter().find(|(language, _)| *language == unit.language()).map_or("", |(_, project)| project.as_str());
        flow_key(store.release, unit, project)
    }

    /// The stored entry under `key` that holds what `readers` give.
    fn stored(store: Store, key: &str, readers: Readers) -> Option<FileEntry> {
        let entry = store.cache.read(key).and_then(|text| decode(&text))?;
        (entry.summary.is_some() == readers.summarizer.is_some() && entry.graphs.is_some() == readers.lowering.is_some()).then_some(entry)
    }

    /// The entry of `unit` for the preparation: the stored one, else one built from its text and
    /// stored; none when nothing reads the file.
    pub(super) fn load(&self, unit: &SourceUnit, keep_tree: bool) -> Option<Loaded> {
        let readers = self.readers(unit.language())?;
        let key = self.store.map(|store| (store, self.flow_key(store, unit)));
        if let Some(entry) = key.as_ref().and_then(|(store, key)| Self::stored(*store, key, readers)) {
            self.mark(unit, true);
            #[cfg(any(test, feature = "verify-shared"))]
            let full = verify(unit, readers, &entry);
            return Some(Loaded {
                entry: Some(entry),
                #[cfg(any(test, feature = "verify-shared"))]
                full,
                ..Loaded::default()
            });
        }
        if self.known_unparsed(unit) {
            #[cfg(any(test, feature = "verify-shared"))]
            verify_unparsed(unit, readers);
            return Some(Loaded::default());
        }
        let (mut loaded, clean) = build(unit, readers);
        if !loaded.panicked {
            self.mark(unit, loaded.entry.is_some());
        }
        if !keep_tree {
            loaded.tree = None;
        }
        if let Some((entry, (store, key))) = loaded.entry.as_ref().filter(|_| clean).zip(key) {
            store.cache.write(&key, &encode(entry));
            loaded.stored = true;
        }
        Some(loaded)
    }

    /// The summary of `unit` and whether it was parsed for it: from its entry, else from an entry
    /// that holds a summary only, else built and stored as such an entry. None when the language
    /// of the file has no dependency support; no summary when the file does not parse.
    pub(super) fn summary(&self, unit: &SourceUnit) -> Option<(Option<FileSummary>, bool)> {
        let readers = self.readers(unit.language()).filter(|readers| readers.summarizer.is_some())?;
        let readers_of_summary = Readers { lowering: None, ..readers };
        if let Some(store) = self.store {
            if let Some(entry) = Self::stored(store, &self.flow_key(store, unit), readers) {
                #[cfg(any(test, feature = "verify-shared"))]
                verify(unit, readers, &entry);
                self.mark(unit, true);
                return Some((entry.summary, false));
            }
            if let Some(entry) = store.cache.read(&summary_key(store.release, unit)).and_then(|text| decode(&text)).filter(|entry| entry.summary.is_some()) {
                #[cfg(any(test, feature = "verify-shared"))]
                assert!(build(unit, readers_of_summary).0.entry.and_then(|fresh| fresh.summary) == entry.summary, "the stored summary of {} differs", unit.path());
                self.mark(unit, true);
                return Some((entry.summary, false));
            }
        }
        if self.known_unparsed(unit) {
            #[cfg(any(test, feature = "verify-shared"))]
            verify_unparsed(unit, readers);
            return Some((None, false));
        }
        let (loaded, clean) = build(unit, readers_of_summary);
        if !loaded.panicked {
            self.mark(unit, loaded.entry.is_some());
        }
        let entry = loaded.entry.filter(|_| clean);
        if let Some((entry, store)) = entry.as_ref().zip(self.store) {
            store.cache.write(&summary_key(store.release, unit), &encode(entry));
        }
        Some((entry.and_then(|entry| entry.summary), true))
    }
}

impl Entries<'_> {
    /// Whether the files of `language` are read for the preparation, when it runs.
    pub(super) fn reads(&self, language: AnalysisLanguage) -> bool {
        self.readers(language).is_some()
    }

    /// Whether the frontend of `unit` panics on it. The mark of the file, which every preparation
    /// that reads it writes, says that it does not; a file without one is parsed, so a file that
    /// fails is tried again in every run.
    pub(super) fn panics(&self, unit: &SourceUnit) -> bool {
        let Some(support) = self.frontends.iter().find(|support| support.language() == unit.language()) else { return false };
        let Some(store) = self.store else { return support.parse(unit).is_none() };
        if store.cache.contains(&parsed_key(store.release, unit)) {
            return false;
        }
        let Some(result) = support.parse(unit) else { return true };
        self.mark(unit, result.diagnostics.is_empty());
        false
    }

    /// Records whether `unit` parses, when no run has recorded it yet.
    fn mark(&self, unit: &SourceUnit, parses: bool) {
        let Some(store) = self.store else { return };
        let key = parsed_key(store.release, unit);
        if !store.cache.contains(&key) {
            store.cache.write(&key, if parses { PARSES } else { UNPARSED });
        }
    }

    /// Whether a run found that `unit` does not parse.
    fn known_unparsed(&self, unit: &SourceUnit) -> bool {
        let read = |store: Store| store.cache.read(&parsed_key(store.release, unit));
        self.store.and_then(read).is_some_and(|mark| mark == UNPARSED)
    }
}

/// What `readers` make of `unit`, and whether nothing failed, so that it may be stored.
fn build(unit: &SourceUnit, readers: Readers) -> (Loaded, bool) {
    let failed = Loaded { parsed: true, ..Loaded::default() };
    let Some(parsed) = readers.support.parse(unit) else { return (Loaded { panicked: true, ..failed }, false) };
    if !parsed.diagnostics.is_empty() {
        return (failed, false);
    }
    let summary = readers.summarizer.map(|summarizer| summarizer.summarize(unit, &parsed.tree));
    let lowered = readers.lowering.map(|lowering| lowering.lower(unit, &parsed.tree));
    let clean = lowered.as_ref().is_none_or(|lowered| lowered.failures.is_empty());
    let graphs = lowered.map(|lowered| lowered.graphs);
    let read_tree = graphs.is_some() && reads_related_trees(unit.language());
    let entry = FileEntry {
        summary,
        graphs: graphs.as_deref().map(slim),
        tree_digest: read_tree.then(|| tree_digest(&parsed.tree)),
        subtype_names: subtypes::names_of(unit),
    };
    let loaded = Loaded {
        entry: Some(entry),
        tree: Some(parsed.tree),
        #[cfg(any(test, feature = "verify-shared"))]
        full: graphs,
        ..failed
    };
    (loaded, clean)
}

/// Verify mode: panics, naming the file and the part, when the stored `entry` of `unit` differs from
/// one built now; gives the graphs with all their nodes.
#[cfg(any(test, feature = "verify-shared"))]
fn verify(unit: &SourceUnit, readers: Readers, entry: &FileEntry) -> Option<Vec<ControlFlowGraph>> {
    let (fresh, _) = build(unit, readers);
    let path = unit.path();
    assert!(fresh.entry.is_some(), "{path} has a stored entry and does not parse");
    let built = fresh.entry?;
    let FileEntry { summary, graphs, tree_digest, subtype_names } = &built;
    assert!(*summary == entry.summary, "the stored summary of {path} differs");
    assert!(*graphs == entry.graphs, "the stored slim graphs of {path} differ");
    assert!(*tree_digest == entry.tree_digest, "the stored tree digest of {path} differs");
    assert!(*subtype_names == entry.subtype_names, "the stored subtype names of {path} differ");
    fresh.full
}

/// Verify mode: panics when the file that a mark calls unparsed gives an entry or a panic now.
#[cfg(any(test, feature = "verify-shared"))]
fn verify_unparsed(unit: &SourceUnit, readers: Readers) {
    let (fresh, _) = build(unit, readers);
    assert!(fresh.entry.is_none() && !fresh.panicked, "{} is marked as unparsed and is not", unit.path());
}

#[cfg(test)]
mod tests;
