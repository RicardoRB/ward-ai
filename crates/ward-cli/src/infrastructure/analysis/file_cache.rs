//! The analysis result cache on disk: one file per entry under `.ward/cache/analysis` of the project,
//! named by its key. An entry is written to a temporary file and renamed, so a reader never sees a
//! partial one.

use crate::application::analysis::AnalysisCaches;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::port::AnalysisCache;

const DIRECTORY: &str = ".ward/cache/analysis";
const SUFFIX: &str = ".json";
const TEMPORARY: &str = ".tmp";

/// Opens the file cache of a project.
pub struct FileAnalysisCaches;

impl AnalysisCaches for FileAnalysisCaches {
    fn open(&self, root: &Path) -> Arc<dyn AnalysisCache> {
        Arc::new(FileAnalysisCache { directory: root.join(DIRECTORY) })
    }
}

struct FileAnalysisCache {
    directory: PathBuf,
}

impl AnalysisCache for FileAnalysisCache {
    fn read(&self, key: &str) -> Option<String> {
        fs::read_to_string(self.directory.join(format!("{key}{SUFFIX}"))).ok()
    }

    fn contains(&self, key: &str) -> bool {
        self.directory.join(format!("{key}{SUFFIX}")).is_file()
    }

    fn write(&self, key: &str, value: &str) {
        let stored = fs::create_dir_all(&self.directory).and_then(|()| {
            let temporary = self.directory.join(format!("{key}{TEMPORARY}-{}", std::process::id()));
            fs::write(&temporary, value)?;
            fs::rename(&temporary, self.directory.join(format!("{key}{SUFFIX}")))
        });
        if stored.is_err() {
            log::trace!("event=cache-write-failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_written_is_read_back_and_a_missing_key_is_empty() {
        let root = std::env::temp_dir().join(format!("ward-cache-{}", std::process::id()));
        let cache = FileAnalysisCaches.open(&root);
        assert_eq!(cache.read("k"), None);
        cache.write("k", "{\"a\":1}");
        assert_eq!(cache.read("k").as_deref(), Some("{\"a\":1}"));
        assert!(root.join(".ward/cache/analysis/k.json").is_file());
        let _ = fs::remove_dir_all(&root);
    }
}
