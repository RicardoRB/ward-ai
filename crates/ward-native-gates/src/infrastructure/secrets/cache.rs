//! Keeps the results of the secret rules under `.ward/cache/secrets/`, one file per key.

use crate::domain::secrets::cache::ResultCache;
use std::path::{Path, PathBuf};

pub struct FileResultCache {
    directory: PathBuf,
}

impl FileResultCache {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self { directory: [".ward", "cache", "secrets"].iter().fold(root.to_path_buf(), |path, part| path.join(part)) }
    }

    fn entry(&self, key: &str) -> Option<PathBuf> {
        let safe = !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric());
        safe.then(|| self.directory.join(format!("{key}.json")))
    }
}

impl ResultCache for FileResultCache {
    fn read(&self, key: &str) -> Option<String> {
        std::fs::read_to_string(self.entry(key)?).ok()
    }

    /// Goes through a temporary file that is moved into place, so a reader never sees half of an
    /// entry; a failure only costs the cache.
    fn write(&self, key: &str, value: &str) {
        let Some(entry) = self.entry(key) else { return };
        let temporary = self.directory.join(format!("{key}-{}.tmp", std::process::id()));
        let written = std::fs::create_dir_all(&self.directory).and_then(|()| std::fs::write(&temporary, value)).and_then(|()| std::fs::rename(&temporary, &entry));
        if written.is_err() {
            if let Err(error) = std::fs::remove_file(&temporary) {
                log::trace!("event=secrets-cache result=temporary-kept error={error}");
            }
            log::trace!("event=secrets-cache result=not-written");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_written_read_back_and_a_key_with_a_separator_is_refused() {
        let root = std::env::temp_dir().join(format!("ward-secrets-cache-{}", std::process::id()));
        if root.exists() {
            std::fs::remove_dir_all(&root).expect("clean");
        }
        let cache = FileResultCache::new(&root);
        assert_eq!(cache.read("abc"), None);
        cache.write("abc", "[]");
        assert_eq!(cache.read("abc").as_deref(), Some("[]"));
        cache.write("../escape", "x");
        assert_eq!(cache.read("../escape"), None);
        assert!(!root.join(".ward/cache/escape.json").exists());
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}
