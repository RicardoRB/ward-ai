//! A cache that keeps one file per key under a directory. It does not read the 0.12.x cache: the
//! caller names a directory of its own, and entries are only found under the keys this engine wrote.
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::port::AnalysisCache;

/// Entries are `<key>.json`; a write goes through a temporary file, so a reader never sees half of
/// an entry.
#[derive(Debug, Clone)]
pub struct FileAnalysisCache {
    directory: PathBuf,
}

impl FileAnalysisCache {
    /// A cache in `directory`, created on the first write.
    #[must_use]
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
        }
    }

    fn entry(&self, key: &str) -> Option<PathBuf> {
        let safe = !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        safe.then(|| self.directory.join(format!("{key}.json")))
    }

    fn store(&self, entry: &Path, value: &str) -> std::io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        let temporary = self.directory.join(format!("{}.tmp", std::process::id()));
        fs::write(&temporary, value)?;
        fs::rename(&temporary, entry)
    }
}

impl AnalysisCache for FileAnalysisCache {
    fn read(&self, key: &str) -> Option<String> {
        fs::read_to_string(self.entry(key)?).ok()
    }

    fn contains(&self, key: &str) -> bool {
        self.entry(key).is_some_and(|entry| entry.is_file())
    }

    fn write(&self, key: &str, value: &str) {
        let Some(entry) = self.entry(key) else { return };
        if self.store(&entry, value).is_err() {
            log::trace!("event=cache-write-failed");
        }
    }
}
