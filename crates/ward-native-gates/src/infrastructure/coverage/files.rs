//! The project folders and files a coverage run looks at.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MODULE_DEPTH: usize = 4;
const SKIPPED: [&str; 7] = ["target", "build", "dist", "node_modules", "mutants", ".git", ".ward"];

/// The root and the folders below it down to four levels, without build output or hidden folders.
pub fn module_directories(root: &Path) -> Vec<PathBuf> {
    let mut found = vec![root.to_path_buf()];
    below(root, 1, &mut found);
    found
}

fn below(directory: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if depth > MODULE_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(directory) else { return };
    let mut folders: Vec<PathBuf> = entries.flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())).map(|entry| entry.path()).collect();
    folders.sort();
    for folder in folders {
        let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        if !SKIPPED.contains(&name.as_str()) && !name.starts_with('.') {
            found.push(folder.clone());
            below(&folder, depth + 1, found);
        }
    }
}

/// The files under `root` whose root-relative path matches the glob (`java.nio` glob syntax), sorted.
pub fn matching(root: &Path, glob: &str) -> Vec<PathBuf> {
    let Ok(pattern) = crate::domain::path_glob::path_glob(glob) else { return Vec::new() };
    let mut files = Vec::new();
    collect(root, root, &pattern, &mut files);
    files.sort();
    files
}

fn collect(root: &Path, directory: &Path, pattern: &regex::Regex, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            collect(root, &path, pattern, files);
        } else if kind.is_file() && pattern.is_match(&path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/")) {
            files.push(path);
        }
    }
}

/// When the file was last written; the epoch when it cannot be told.
pub fn modified(file: &Path) -> SystemTime {
    fs::metadata(file).and_then(|meta| meta.modified()).unwrap_or(SystemTime::UNIX_EPOCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_skip_build_output_and_globs_match_relative_paths() {
        let dir = std::env::temp_dir().join(format!("ward-covfiles-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clean");
        }
        for folder in ["a/b", "target/x", ".hidden/y"] {
            assert!(fs::create_dir_all(dir.join(folder)).is_ok());
        }
        assert!(fs::write(dir.join("a/b/cov.lcov"), "x").is_ok() && fs::write(dir.join("a/c.lcov"), "x").is_ok());
        let names: Vec<String> = module_directories(&dir).iter().map(|path| path.strip_prefix(&dir).unwrap_or(path).to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(names, ["", "a", "a/b"]);
        assert_eq!(matching(&dir, "a/**/*.lcov").len(), 2);
        assert_eq!(matching(&dir, "**/*.lcov").len(), 2);
        assert!(matching(&dir, "[").is_empty());
        assert!(modified(&dir.join("a/c.lcov")) > SystemTime::UNIX_EPOCH && modified(&dir.join("none")) == SystemTime::UNIX_EPOCH);
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
