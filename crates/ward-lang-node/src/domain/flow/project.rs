//! The functions of the files of a project that never return. The names a file declares are kept in
//! the cache of the run, so only a changed file is parsed again (#1406).

use super::names::module_of;
use super::never::declared;
use std::collections::BTreeSet;
use std::fmt::Debug;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{AnalysisCache, ProjectContext};
use ward_analysis_engine::domain::regex::Builtin;

static MENTIONS: LazyLock<Builtin> = LazyLock::new(|| Builtin::new(":\\s*never\\b"));

/// How the facts of a file are kept in the cache of a run.
pub trait FactEntries: Debug + Send + Sync {
    /// The key of the facts of the file at `path` that holds `text`.
    fn key(&self, path: &str, text: &str) -> String;

    /// The text of the entry of the never-returning functions `names` of a file.
    fn encode(&self, names: &BTreeSet<String>) -> String;

    /// The names in `text`; none when `text` is not exactly one entry.
    fn decode(&self, text: &str) -> Option<BTreeSet<String>>;
}

/// The cache of a run and how the facts of a file are kept in it.
type Store<'p> = (&'p dyn AnalysisCache, &'p dyn FactEntries);

/// What was read of one file.
#[derive(Default)]
struct FileNames {
    /// The bare names of the functions it declares.
    names: BTreeSet<String>,
    parsed: bool,
    /// The size of the entry written for it.
    stored: Option<usize>,
}

/// The `module.name` of every never-returning function of the TypeScript and JavaScript files of
/// `project`. Only a file whose text has a `: never` return type is read: from the entry that
/// `entries` kept in the cache of the run, else by parsing it on the threads of the project.
pub(super) fn never_returning(project: &ProjectContext, entries: Option<&dyn FactEntries>) -> BTreeSet<String> {
    let mentioned = project.limit.map(&project.units, mentions);
    let files: Vec<&SourceUnit> = project.units.iter().zip(mentioned).filter_map(|(unit, found)| found.then_some(unit)).collect();
    let store: Option<Store> = project.cache.as_deref().map(|cache| cache as &dyn AnalysisCache).zip(entries);
    let read = project.limit.map(&files, |unit| read_file(project, store, unit));
    log_read(&read);
    files
        .iter()
        .zip(read)
        .flat_map(|(unit, file)| {
            let module = module_of(unit.path());
            file.names.into_iter().map(move |name| format!("{module}.{name}"))
        })
        .collect()
}

fn mentions(unit: &SourceUnit) -> bool {
    let script = matches!(unit.language(), AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript);
    script && unit.text().contains("never") && MENTIONS.is_match(unit.text())
}

/// The names of `unit`, from its stored entry or from its tree. A file that does not parse declares
/// none and is not stored.
fn read_file(project: &ProjectContext, store: Option<Store>, unit: &SourceUnit) -> FileNames {
    let entry = store.map(|(cache, entries)| (cache, entries, entries.key(unit.path(), unit.text())));
    if let Some(names) = entry.as_ref().and_then(|(cache, entries, key)| entries.decode(&cache.read(key)?)) {
        return FileNames { names, ..FileNames::default() };
    }
    let parsed = project.frontend.parse(unit);
    if !parsed.diagnostics.is_empty() {
        return FileNames { parsed: true, ..FileNames::default() };
    }
    let names = declared(&parsed.tree);
    let stored = entry.map(|(cache, entries, key)| {
        let text = entries.encode(&names);
        cache.write(&key, &text);
        text.len()
    });
    FileNames { names, parsed: true, stored }
}

fn log_read(read: &[FileNames]) {
    let parsed = read.iter().filter(|file| file.parsed).count();
    let stored = read.iter().filter(|file| file.stored.is_some()).count();
    let bytes: usize = read.iter().filter_map(|file| file.stored).sum();
    log::debug!("event=node-project-facts files={} parsed={parsed} cached={} stored={stored} bytes={bytes}", read.len(), read.len() - parsed);
}
