//! The file system adapter of the partial-check plan.

use crate::domain::partial::PathExistence;
use crate::domain::paths;
use crate::domain::project::PathKinds;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct FilePathExistence;

impl PathExistence for FilePathExistence {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    /// Resolves symbolic links in the nearest existing ancestor, so a deleted file is canonicalised
    /// too; the path is returned only normalised when no ancestor can be resolved.
    fn canonical(&self, path: &Path) -> PathBuf {
        let absolute = paths::normalize(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
        let Some(existing) = absolute.ancestors().find(|ancestor| ancestor.exists()) else {
            return absolute;
        };
        match (existing.canonicalize(), absolute.strip_prefix(existing)) {
            (Ok(real), Ok(rest)) if rest.as_os_str().is_empty() => real,
            (Ok(real), Ok(rest)) => real.join(rest),
            _ => absolute,
        }
    }
}

impl PathKinds for FilePathExistence {
    fn is_directory(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn links_are_resolved_in_the_nearest_existing_ancestor() {
        let dir = fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("ward-cli-exists-{}", std::process::id()));
        fs::create_dir_all(dir.join("real")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let adapter = FilePathExistence;
        assert!(adapter.exists(&dir.join("real")));
        assert!(!adapter.exists(&dir.join("nothing")));
        #[cfg(unix)]
        assert_eq!(adapter.canonical(&dir.join("link/gone/../deleted.py")), dir.join("real/deleted.py"));
        assert_eq!(adapter.canonical(&dir.join("./real/../real")), dir.join("real"));
        assert_eq!(adapter.canonical(&dir.join("real")).to_str(), dir.join("real").to_str());
        fs::remove_dir_all(dir).unwrap();
    }
}
