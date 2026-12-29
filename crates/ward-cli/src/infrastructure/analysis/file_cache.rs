//! The analysis result cache on disk: one file per entry under `analysis` of the cache folder, named
//! by its key. The folder is `.ward/cache` of the project, or the one `$WARD_CACHE_DIR` or `[cache]
//! directory` of `ward.toml` names (the variable wins; a relative path starts at the folder of the `ward.toml` the run read), so
//! checkouts of one project can share it: a key holds the version, the rules, the root-relative path
//! and the text of a unit, never where the checkout is. An entry is written to a temporary file and
//! renamed, so a reader never sees a partial one. A read sets the entry's modification time, and the
//! end of a run removes the least recently used entries beyond `[cache] max-size-mib`. A check after
//! an edit lists them only when the last listing, which a marker file beside the folder dates, is
//! ten minutes old, or when the run wrote much itself.

use crate::infrastructure::best_effort::best_effort;
use crate::application::analysis::AnalysisCaches;
use crate::domain::config::CacheSettings;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use ward_analysis_api::domain::port::AnalysisCache;

const DEFAULT_FOLDER: &str = ".ward/cache";
const DIRECTORY: &str = "analysis";
const SUFFIX: &str = ".json";
const TEMPORARY: &str = ".tmp";
const MIB: u64 = 1024 * 1024;
/// A check after an edit that itself wrote more than this lists the entries. An edit of one file
/// writes a few MiB at most; a run that fills the cache, as the first one of a new build does,
/// writes tens, and must not leave them beyond the limit until the next listing.
const MUCH_WRITTEN: u64 = 16 * MIB;
/// The same for a small limit: one part in this many of it.
const MUCH_OF_LIMIT: u64 = 16;
/// Beside the folder of the entries; its modification time is that of the last listing.
const MARKER: &str = "analysis-scanned";
/// How long after a listing a check after an edit does not list again. Listing costs time on every
/// edit and grows with the cache. What checks write meanwhile is beyond the limit until the next
/// listing, at worst about 400 MiB: one large file of a large project checked without a pause.
const LISTED_LATELY: Duration = Duration::from_secs(10 * 60);

/// Opens the file cache of a project; `directory` is `$WARD_CACHE_DIR`, read by the caller.
#[derive(Default)]
pub struct FileAnalysisCaches {
    directory: Option<String>,
}

impl FileAnalysisCaches {
    #[must_use]
    pub const fn new(directory: Option<String>) -> Self {
        Self { directory }
    }

    fn cache(&self, root: &Path, settings: &CacheSettings) -> FileAnalysisCache {
        let chosen = self.directory.clone().filter(|text| !text.trim().is_empty()).or_else(|| settings.directory.clone());
        // The folder of the ward.toml the run read, so the members of a repository share one cache.
        let base = if settings.base.as_os_str().is_empty() { root } else { settings.base.as_path() };
        let folder = chosen.as_deref().map_or_else(|| root.join(DEFAULT_FOLDER), |text| base.join(text));
        let directory = folder.join(DIRECTORY);
        log::debug!("event=analysis-cache-open shared={} max_size_mib={}", chosen.is_some(), settings.max_size_mib);
        FileAnalysisCache { directory, limit: settings.max_size_mib.saturating_mul(MIB), written: AtomicUsize::new(0), bytes: AtomicU64::new(0) }
    }
}

impl AnalysisCaches for FileAnalysisCaches {
    fn open(&self, root: &Path, settings: &CacheSettings) -> Arc<dyn AnalysisCache> {
        Arc::new(self.cache(root, settings))
    }
}

struct FileAnalysisCache {
    directory: PathBuf,
    /// The most bytes the entries may hold after a run; 0 keeps them all.
    limit: u64,
    /// Numbers the temporary files, so two writers of one key in a process never share one.
    written: AtomicUsize,
    /// The bytes of the entries written here.
    bytes: AtomicU64,
}

impl FileAnalysisCache {
    fn entry(&self, key: &str) -> PathBuf {
        self.directory.join(format!("{key}{SUFFIX}"))
    }

    /// Lists the entries, removes what is beyond the limit and dates the marker.
    fn list(&self) {
        let listed = SystemTime::now();
        if self.prune().is_some() {
            // Without a marker the next check after an edit lists again.
            best_effort("cache-marker-failed", fs::File::create(self.marker()).and_then(|marker| marker.set_modified(listed)));
        }
    }

    fn marker(&self) -> PathBuf {
        self.directory.with_file_name(MARKER)
    }

    /// Whether the marker dates a listing less than [`LISTED_LATELY`] before now.
    fn listed_lately(&self) -> bool {
        let marker = fs::metadata(self.marker()).ok().filter(fs::Metadata::is_file);
        let age = marker.and_then(|marker| marker.modified().ok()).and_then(|listed| SystemTime::now().duration_since(listed).ok());
        age.is_some_and(|age| age < LISTED_LATELY)
    }

    /// The end of a check after an edit; true when it listed the entries. Between two listings the
    /// entries can pass the limit by what such checks write.
    fn finish_edit(&self) -> bool {
        let much = MUCH_WRITTEN.min(self.limit / MUCH_OF_LIMIT);
        let lists = self.limit > 0 && (self.bytes.load(Ordering::Relaxed) > much || !self.listed_lately());
        log::debug!("event=analysis-cache-after-edit listed={lists}");
        if lists {
            self.list();
        }
        lists
    }

    /// Removes the least recently modified entries until the rest fits the limit; gives the bytes
    /// left, none when the entries cannot be listed.
    fn prune(&self) -> Option<u64> {
        let listing = fs::read_dir(&self.directory).ok()?;
        let mut entries: Vec<(SystemTime, u64, PathBuf)> = listing
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(SUFFIX))
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                Some((meta.modified().ok()?, meta.len(), entry.path()))
            })
            .collect();
        let mut total: u64 = entries.iter().map(|(_, size, _)| size).sum();
        if total <= self.limit {
            return Some(total);
        }
        entries.sort();
        let mut removed: usize = 0;
        for (_, size, path) in entries {
            if total <= self.limit {
                break;
            }
            if fs::remove_file(path).is_ok() {
                total -= size;
                removed += 1;
            }
        }
        log::debug!("event=analysis-cache-pruned removed={removed} bytes={total}");
        Some(total)
    }
}

impl AnalysisCache for FileAnalysisCache {
    fn read(&self, key: &str) -> Option<String> {
        let path = self.entry(key);
        // Opened for writing too, so the hit can set the modification time the pruning orders by.
        if let Ok(mut file) = fs::OpenOptions::new().read(true).write(true).open(&path) {
            best_effort("cache-touch-failed", file.set_modified(SystemTime::now()));
            let mut text = String::new();
            return file.read_to_string(&mut text).ok().map(|_| text);
        }
        fs::read_to_string(path).ok()
    }

    fn contains(&self, key: &str) -> bool {
        self.entry(key).is_file()
    }

    fn write(&self, key: &str, value: &str) {
        let stored = fs::create_dir_all(&self.directory).and_then(|()| {
            let number = self.written.fetch_add(1, Ordering::Relaxed);
            let temporary = self.directory.join(format!("{key}{TEMPORARY}-{}-{number}", std::process::id()));
            fs::write(&temporary, value)?;
            fs::rename(&temporary, self.entry(key)).inspect_err(|_| {
                best_effort("cache-temporary-removal-failed", fs::remove_file(&temporary));
            })
        });
        match stored {
            Ok(()) => {
                self.bytes.fetch_add(value.len() as u64, Ordering::Relaxed);
            }
            Err(_) => log::trace!("event=cache-write-failed"),
        }
    }

    fn finish(&self) {
        if self.limit > 0 {
            self.list();
        }
    }

    fn finish_after_edit(&self) {
        self.finish_edit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_written_is_read_back_and_a_missing_key_is_empty() {
        let root = std::env::temp_dir().join(format!("ward-cache-{}", std::process::id()));
        let cache = FileAnalysisCaches::default().open(&root, &CacheSettings::default());
        assert_eq!(cache.read("k"), None);
        cache.write("k", "{\"a\":1}");
        assert_eq!(cache.read("k").as_deref(), Some("{\"a\":1}"));
        assert!(root.join(".ward/cache/analysis/k.json").is_file());
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("ward-cache-{name}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(&root).expect("create");
        root
    }

    #[test]
    fn the_variable_wins_over_ward_toml_and_a_relative_folder_starts_at_the_root() {
        let root = scratch("choice");
        let file = CacheSettings { directory: Some("from-file".to_owned()), ..CacheSettings::default() };
        FileAnalysisCaches::default().open(&root, &file).write("a", "1");
        FileAnalysisCaches::new(Some("from-variable".to_owned())).open(&root, &file).write("b", "2");
        assert!(root.join("from-file/analysis/a.json").is_file());
        assert!(root.join("from-variable/analysis/b.json").is_file());
        let absolute = scratch("absolute-target");
        FileAnalysisCaches::new(Some(absolute.to_string_lossy().into_owned())).open(&root, &file).write("c", "3");
        assert!(absolute.join("analysis/c.json").is_file());
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&absolute));
    }

    #[test]
    fn a_member_project_uses_the_folder_of_the_file_the_run_read() {
        let (repository, member) = (scratch("repository"), scratch("member"));
        let settings = CacheSettings { base: repository.clone(), directory: Some("shared".to_owned()), ..CacheSettings::default() };
        FileAnalysisCaches::default().open(&member, &settings).write("k", "v");
        assert!(repository.join("shared/analysis/k.json").is_file() && !member.join(".ward").exists());
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&repository));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&member));
    }

    #[test]
    fn two_checkouts_share_one_folder() {
        let (first, second, shared) = (scratch("first"), scratch("second"), scratch("shared"));
        let caches = FileAnalysisCaches::new(Some(shared.to_string_lossy().into_owned()));
        caches.open(&first, &CacheSettings::default()).write("k", "from the first");
        assert_eq!(caches.open(&second, &CacheSettings::default()).read("k").as_deref(), Some("from the first"));
        for root in [first, second, shared] {
            crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
        }
    }

    #[test]
    fn concurrent_writers_of_one_key_leave_a_complete_entry() {
        let root = scratch("concurrent");
        let cache = FileAnalysisCaches::default().open(&root, &CacheSettings::default());
        let value = "x".repeat(200_000);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| (0..20).for_each(|_| cache.write("same", &value)));
            }
            scope.spawn(|| (0..200).for_each(|_| assert!(cache.read("same").is_none_or(|text| text == value), "a partial entry was read")));
        });
        assert_eq!(cache.read("same").as_deref(), Some(value.as_str()));
        let leftovers = fs::read_dir(root.join(".ward/cache/analysis")).expect("list").filter_map(Result::ok).filter(|entry| entry.file_name().to_string_lossy().contains(TEMPORARY)).count();
        assert_eq!(leftovers, 0);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }

    #[test]
    fn the_end_of_a_run_removes_the_least_recently_used_entries_beyond_the_limit() {
        let root = scratch("prune");
        let cache = FileAnalysisCaches::default().open(&root, &CacheSettings { max_size_mib: 1, ..CacheSettings::default() });
        let half = "y".repeat(600 * 1024);
        for key in ["old", "middle", "new"] {
            cache.write(key, &half);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        // Reading the oldest entry makes it the most recently used one.
        assert!(cache.read("old").is_some());
        cache.finish();
        assert!(cache.contains("old"), "the entry read last stays");
        assert!(!cache.contains("middle") && !cache.contains("new"), "the least recently used entries go until the rest fits");
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }

    const KIB: usize = 1024;

    fn small() -> CacheSettings {
        CacheSettings { max_size_mib: 1, ..CacheSettings::default() }
    }

    fn held(root: &Path) -> u64 {
        fs::read_dir(root.join(".ward/cache/analysis")).expect("list").filter_map(Result::ok).map(|entry| entry.metadata().expect("metadata").len()).sum()
    }

    /// An entry larger than the limit that no cache of the test wrote: it is gone once the entries
    /// were listed.
    fn beyond_the_limit(root: &Path) -> std::path::PathBuf {
        let path = root.join(".ward/cache/analysis/large.json");
        fs::write(&path, "u".repeat(2 * KIB * KIB)).expect("write");
        path
    }

    fn date(marker: &Path, time: SystemTime) {
        fs::File::options().write(true).open(marker).expect("open").set_modified(time).expect("date");
    }

    /// A cache of a folder that a run has listed just now.
    fn listed(root: &Path) -> FileAnalysisCache {
        let caches = FileAnalysisCaches::default();
        let first = caches.cache(root, &small());
        first.write("first", "a");
        first.finish();
        caches.cache(root, &small())
    }

    fn remove(root: &Path) {
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    #[test]
    fn a_check_after_an_edit_does_not_list_the_entries_soon_after_a_listing() {
        let root = scratch("lately");
        let cache = listed(&root);
        let large = beyond_the_limit(&root);
        cache.write("small", "b");
        assert!(!cache.finish_edit() && large.exists());
        remove(&root);
    }

    #[test]
    fn a_check_after_an_edit_lists_when_the_marker_is_old_from_the_future_or_missing() {
        let root = scratch("marker");
        let cache = listed(&root);
        let marker = root.join(".ward/cache/analysis-scanned");
        for time in [SystemTime::now() - LISTED_LATELY, SystemTime::now() + LISTED_LATELY] {
            date(&marker, time);
            let large = beyond_the_limit(&root);
            assert!(cache.finish_edit() && !large.exists());
            assert!(!cache.finish_edit(), "the listing dates the marker anew");
        }
        fs::remove_file(&marker).expect("remove");
        let large = beyond_the_limit(&root);
        assert!(cache.finish_edit() && !large.exists() && marker.exists());
        remove(&root);
    }

    #[test]
    fn a_marker_that_cannot_be_written_makes_every_check_after_an_edit_list() {
        let root = scratch("unwritable");
        let cache = listed(&root);
        let marker = root.join(".ward/cache/analysis-scanned");
        fs::remove_file(&marker).expect("remove");
        fs::create_dir(&marker).expect("a folder in its place");
        assert!(cache.finish_edit() && cache.finish_edit());
        remove(&root);
    }

    #[test]
    fn a_check_after_an_edit_that_wrote_much_lists_and_brings_the_entries_under_the_limit() {
        let root = scratch("much");
        let caches = FileAnalysisCaches::default();
        let first = caches.cache(&root, &small());
        first.write("first", &"a".repeat(1000 * KIB));
        first.finish();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let cache = caches.cache(&root, &small());
        cache.write("second", &"b".repeat(100 * KIB));
        assert!(cache.finish_edit());
        assert!(!cache.contains("first") && cache.contains("second"));
        assert!(held(&root) <= MIB);
        remove(&root);
    }

    #[test]
    fn a_full_run_always_lists() {
        let root = scratch("full-lists");
        let cache = listed(&root);
        let large = beyond_the_limit(&root);
        cache.finish();
        assert!(!large.exists());
        remove(&root);
    }

    #[test]
    fn a_limit_of_zero_keeps_every_entry_and_writes_no_marker() {
        let root = scratch("no-limit");
        let cache = FileAnalysisCaches::default().cache(&root, &CacheSettings { max_size_mib: 0, ..CacheSettings::default() });
        cache.write("first", "a");
        assert!(!cache.finish_edit());
        cache.finish();
        assert!(cache.contains("first") && !root.join(".ward/cache/analysis-scanned").exists());
        remove(&root);
    }
}
