//! The working tree as the gate reads it: files under the project root.

use crate::domain::api_compat::WorkingFiles;
use std::fs;
use std::path::{Path, PathBuf};

/// Lists and reads files of the file system.
#[derive(Debug, Default)]
pub struct FileSystemWorkingFiles;

fn walk(directory: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        log::warn!("event=working-files-list-failed");
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, found);
        } else if path.is_file() {
            found.push(path);
        }
    }
}

impl WorkingFiles for FileSystemWorkingFiles {
    fn files(&self, root: &Path, directory: &str) -> Vec<String> {
        let base = root.join(directory);
        if !base.is_dir() {
            return Vec::new();
        }
        let mut paths = Vec::new();
        walk(&base, &mut paths);
        let mut names: Vec<String> = paths
            .iter()
            .filter_map(|file| file.strip_prefix(&base).ok())
            .map(|relative| relative.to_string_lossy().replace('\\', "/"))
            .collect();
        names.sort();
        names
    }

    fn read(&self, root: &Path, path: &str) -> Option<String> {
        fs::read_to_string(root.join(path)).ok()
    }
}
