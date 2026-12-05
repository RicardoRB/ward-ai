//! Reads project files from the local file system.

use crate::application::openapi::ProjectFiles;
use std::path::{Component, Path, PathBuf};

pub struct FileSystemProjectFiles;

/// `root` joined with `path`, with `.` and `..` resolved without touching the disk.
fn normalized(root: &Path, path: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for part in root.join(path).components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

impl ProjectFiles for FileSystemProjectFiles {
    fn exists(&self, root: &Path, path: &str) -> bool {
        root.join(path).is_file()
    }

    fn read(&self, root: &Path, path: &str) -> Option<String> {
        let file = normalized(root, path);
        if !file.starts_with(normalized(root, "")) {
            return None;
        }
        std::fs::read_to_string(&file)
            .inspect_err(|error| log::debug!("event=project-file-read-failed error={:?}", error.kind()))
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_outside_the_root_is_not_read() {
        let directory = std::env::temp_dir().join(format!("ward-openapi-files-{}", std::process::id()));
        std::fs::create_dir_all(directory.join("project")).expect("directory");
        std::fs::write(directory.join("project/a.yaml"), "a: 1\n").expect("file");
        std::fs::write(directory.join("secret.txt"), "x").expect("file");
        let root = directory.join("project");
        assert_eq!(FileSystemProjectFiles.read(&root, "a.yaml").as_deref(), Some("a: 1\n"));
        assert_eq!(FileSystemProjectFiles.read(&root, "../secret.txt"), None);
        assert_eq!(FileSystemProjectFiles.read(&root, "missing.yaml"), None);
        assert!(FileSystemProjectFiles.exists(&root, "a.yaml"));
        std::fs::remove_dir_all(&directory).expect("cleanup");
    }
}
