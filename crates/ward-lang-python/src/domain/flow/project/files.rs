//! The facts of the Python files of a project, and which of them a scan has read. A file is parsed
//! only when a scan reads it and its facts do not say yet what it declares.

use super::super::module_name;
use super::facts::{Declared, UnitFacts, Words};
use super::FactEntries;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{AnalysisCache, ProjectContext};

/// The facts of one file in this run.
pub(super) struct File<'p> {
    pub(super) unit: &'p SourceUnit,
    pub(super) facts: UnitFacts,
    /// The key of its entry, when the run has a cache.
    key: Option<String>,
    /// Whether the cache may not hold these facts.
    unstored: bool,
    /// Whether it was parsed here with diagnostics, so that nothing is stored for it.
    failed: bool,
}

/// The files one scan has read, by path, with the names under which each can be imported.
pub(super) struct Selection {
    unread: Vec<usize>,
    read: BTreeMap<String, (usize, BTreeSet<String>)>,
}

impl Selection {
    pub(super) fn len(&self) -> usize {
        self.read.len()
    }
}

/// The cache of a run and how the facts of a file are kept in it.
type Store<'p> = (&'p dyn AnalysisCache, &'p dyn FactEntries);

/// The facts of the Python files of one project, shared by the scans of one analysis.
pub(crate) struct ProjectFiles<'p> {
    project: &'p ProjectContext,
    pub(super) files: Vec<File<'p>>,
    /// None when the run has no cache or the analysis keeps nothing in it.
    store: Option<Store<'p>>,
    paths: HashSet<&'p str>,
    cached: usize,
    parsed: usize,
}

impl<'p> ProjectFiles<'p> {
    /// The facts of the Python files of `project`: those `entries` kept in the cache of the run,
    /// else the words of their text.
    pub(crate) fn load(project: &'p ProjectContext, entries: Option<&'p dyn FactEntries>) -> Self {
        let units: Vec<&SourceUnit> = project.units.iter().filter(|unit| unit.language() == AnalysisLanguage::Python).collect();
        let store: Option<Store> = project.cache.as_deref().map(|cache| cache as &dyn AnalysisCache).zip(entries);
        let files = project.limit.map(&units, |unit| load_one(store, unit));
        Self {
            project,
            cached: files.iter().filter(|file| !file.unstored).count(),
            files,
            store,
            paths: project.units.iter().map(SourceUnit::path).collect(),
            parsed: 0,
        }
    }

    /// A scan that has read no file yet.
    pub(super) fn selection(&self) -> Selection {
        Selection { unread: (0..self.files.len()).collect(), read: BTreeMap::new() }
    }

    /// Reads the files not read yet by `selection` that `wanted` accepts, parsing on the threads
    /// of the project those whose declarations are not known. A file that fails to parse is read
    /// and declares nothing.
    pub(super) fn read(&mut self, selection: &mut Selection, wanted: impl Fn(&Words) -> bool + Sync) {
        let accepted = self.project.limit.map(&selection.unread, |&index| wanted(&self.files[index].facts.words));
        let mut accepted = accepted.into_iter();
        let (chosen, unread): (Vec<_>, Vec<_>) = std::mem::take(&mut selection.unread).into_iter().partition(|_| accepted.next() == Some(true));
        selection.unread = unread;
        self.parse(&chosen);
        for index in chosen {
            let file = &self.files[index];
            if file.facts.declared.is_some() {
                let path = file.unit.path();
                selection.read.insert(path.to_owned(), (index, module_names(path, &self.paths)));
            }
        }
    }

    /// What the files `selection` has read declare, with their module names, in path order.
    pub(super) fn declared<'s>(&'s self, selection: &'s Selection) -> impl Iterator<Item = (&'s Declared, &'s BTreeSet<String>)> {
        selection.read.values().filter_map(|(index, modules)| Some((self.files[*index].facts.declared.as_ref()?, modules)))
    }

    /// Parses those of the files at `chosen` that need it.
    fn parse(&mut self, chosen: &[usize]) {
        let needed: Vec<usize> = chosen.iter().copied().filter(|&index| self.files[index].facts.declared.is_none() && !self.files[index].failed).collect();
        let results = self.project.limit.map(&needed, |&index| {
            let unit = self.files[index].unit;
            let result = self.project.frontend.parse(unit);
            result.diagnostics.is_empty().then(|| Declared::of(unit, &result.tree))
        });
        self.parsed += needed.len();
        for (index, declared) in needed.into_iter().zip(results) {
            let file = &mut self.files[index];
            file.failed = declared.is_none();
            file.unstored = true;
            file.facts.declared = declared;
        }
    }

    /// Writes the facts that the cache does not hold yet; `scan` names the analysis in the log.
    pub(crate) fn save(self, scan: &str) {
        let written = self.store.map_or_else(Vec::new, |store| self.project.limit.map(&self.files, |file| write_one(store, file)));
        let stored = written.iter().flatten().count();
        let bytes: usize = written.iter().flatten().sum();
        log::debug!("event=python-project-facts scan={scan} files={} parsed={} cached={} stored={stored} bytes={bytes}", self.files.len(), self.parsed, self.cached);
    }
}

/// Writes the entry of `file` when the cache may not hold its facts, and gives its size. Facts
/// without declarations never replace an entry that can be read, which another analysis may have
/// written with them.
fn write_one((cache, entries): Store, file: &File) -> Option<usize> {
    let key = file.key.as_ref().filter(|_| file.unstored && !file.failed)?;
    if file.facts.declared.is_none() && cache.read(key).and_then(|text| entries.decode(&text)).is_some() {
        return None;
    }
    let text = entries.encode(&file.facts);
    cache.write(key, &text);
    Some(text.len())
}

/// The stored facts of `unit`, else those its text gives.
fn load_one<'p>(store: Option<Store>, unit: &'p SourceUnit) -> File<'p> {
    let entry = store.map(|(cache, entries)| (cache, entries, entries.key(unit.path(), unit.text())));
    let stored = entry.as_ref().and_then(|(cache, entries, key)| entries.decode(&cache.read(key)?));
    let unstored = stored.is_none();
    let facts = stored.unwrap_or_else(|| UnitFacts::of_text(unit.text()));
    File { unit, facts, key: entry.map(|(_, _, key)| key), unstored, failed: false }
}

/// The names under which a file can be imported: from the project root and from its package.
fn module_names(path: &str, paths: &HashSet<&str>) -> BTreeSet<String> {
    let mut modules = BTreeSet::new();
    modules.extend(module_name(path));
    modules.extend(package_module(path, paths));
    modules
}

fn package_module(path: &str, paths: &HashSet<&str>) -> Option<String> {
    let parts: Vec<&str> = path.strip_suffix(".py")?.split('/').collect();
    let mut first = parts.len() - 1;
    for folder in (0..parts.len().saturating_sub(1)).rev() {
        if !paths.contains(format!("{}/__init__.py", parts[..=folder].join("/")).as_str()) {
            break;
        }
        first = folder;
    }
    let below = &parts[first..];
    let named = if below.last() == Some(&"__init__") {
        &below[..below.len() - 1]
    } else {
        below
    };
    (!named.is_empty()).then(|| named.join("."))
}
