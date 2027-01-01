//! What each file of a project declares, taken from the cache of the run where an earlier run kept
//! it, else read from its tree (#1406). Entries are looked up and files are parsed on the threads of the
//! run; entries are decoded on the calling thread.

use super::codec;
use super::read::FileDeclarations;
use std::fmt::Debug;
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_api::domain::port::{AnalysisCache, LanguageFrontend, WorkLimit};

/// How the entry of what one file declares is kept in the cache of a run.
pub trait DeclarationEntries: Debug + Send + Sync {
    /// The key of the entry of the file at `path` that holds `text`.
    fn key(&self, path: &str, text: &str) -> String;

    /// The text of the entry that holds `body`.
    fn seal(&self, body: &str) -> String;

    /// The body of `entry`; none when `entry` is not one that `seal` gave.
    fn open<'e>(&self, entry: &'e str) -> Option<&'e str>;
}

/// The cache of a run and how entries are kept in it.
#[derive(Clone, Copy)]
pub(super) struct Store<'p> {
    pub cache: &'p dyn AnalysisCache,
    pub entries: &'p dyn DeclarationEntries,
}

impl Store<'_> {
    /// The body of the entry under `key`; none when there is no entry with its digest.
    fn read(self, key: &str) -> Option<String> {
        let entry = self.cache.read(key)?;
        self.entries.open(&entry).map(str::to_owned)
    }

    /// Writes the entry of `found` under `key` and gives its size; nothing is written for what
    /// cannot be read back.
    fn write(self, key: &str, found: &FileDeclarations) -> Option<usize> {
        let entry = self.entries.seal(&codec::encode(found)?);
        self.cache.write(key, &entry);
        Some(entry.len())
    }
}

/// What one file declares that was parsed now.
struct Parsed {
    found: FileDeclarations,
    /// The size of the entry written for it.
    stored: Option<usize>,
}

/// How the files of a run were loaded, over all the groups they were loaded in.
#[derive(Default)]
pub(super) struct Totals {
    files: usize,
    parsed: usize,
    stored: usize,
    bytes: usize,
}

impl Totals {
    fn add(&mut self, files: usize, parsed: &[Parsed]) {
        let sizes = || parsed.iter().filter_map(|file| file.stored);
        self.files += files;
        self.parsed += parsed.len();
        self.stored += sizes().count();
        self.bytes += sizes().sum::<usize>();
    }

    pub fn log(&self) {
        let Self { files, parsed, stored, bytes } = self;
        log::debug!("event=csharp-declarations files={files} parsed={parsed} cached={} stored={stored} bytes={bytes}", files - parsed);
    }
}

/// What each of `files` declares, in their order: the stored entry, else what `frontend` parses.
/// A file that fails to parse is never stored, so that every run parses it again. What was loaded
/// is added to `totals`.
pub(super) fn load(files: &[&SourceUnit], frontend: &dyn LanguageFrontend, limit: &WorkLimit, store: Option<Store<'_>>, totals: &mut Totals) -> Vec<FileDeclarations> {
    let bodies = limit.map(files, |unit| {
        let key = store.map(|store| store.entries.key(unit.path(), unit.text()));
        let body = store.zip(key.as_deref()).and_then(|(store, key)| store.read(key));
        (key, body)
    });
    // Decoded here, not on the threads: what is decoded is held until the run ends, and memory
    // that a thread allocates and another keeps is memory the allocator reuses badly.
    let looked_up: Vec<Result<FileDeclarations, Option<String>>> = bodies.into_iter().map(|(key, body)| body.and_then(|body| codec::decode(&body)).ok_or(key)).collect();
    let missing: Vec<(&SourceUnit, Option<&str>)> = files.iter().zip(&looked_up).filter_map(|(unit, found)| found.as_ref().err().map(|key| (*unit, key.as_deref()))).collect();
    // A tree lives only while its file is read, so no more trees are held than there are threads.
    let parsed = limit.map(&missing, |&(unit, key)| parse(unit, frontend, store.zip(key)));
    totals.add(files.len(), &parsed);
    let mut fresh = parsed.into_iter();
    looked_up.into_iter().filter_map(|found| found.ok().or_else(|| fresh.next().map(|file| file.found))).collect()
}

fn parse(unit: &SourceUnit, frontend: &dyn LanguageFrontend, kept: Option<(Store<'_>, &str)>) -> Parsed {
    let result = frontend.parse(unit);
    let found = FileDeclarations::read(&result.tree, unit.text());
    let stored = kept.filter(|_| result.diagnostics.is_empty()).and_then(|(store, key)| store.write(key, &found));
    Parsed { found, stored }
}
