//! Paths and text positions of the build files.

use crate::domain::build_policy::BuildFileError;
use std::path::{Component, Path, PathBuf};

pub fn relative(dir: &str, name: &str) -> String {
    if dir.is_empty() { name.to_owned() } else { format!("{dir}/{name}") }
}

pub fn file(root: &Path, dir: &str, name: &str) -> PathBuf {
    root.join(dir).join(name)
}

pub fn read(path: &Path, shown: &str) -> Result<String, BuildFileError> {
    std::fs::read_to_string(path).map_err(|_| BuildFileError::new(shown, "the file could not be read"))
}

/// The 1-based line of a byte index.
pub fn line_at(text: &str, index: usize) -> usize {
    text.as_bytes()[..index.min(text.len())].iter().filter(|byte| **byte == b'\n').count() + 1
}

/// The 1-based line of the first occurrence of the text; 0 when it is absent.
pub fn line_of(text: &str, needle: &str) -> usize {
    text.find(needle).map_or(0, |index| line_at(text, index))
}

/// Resolves `.` and `..` without touching the file system.
pub fn normalize(path: &Path) -> PathBuf {
    let mut parts: Vec<Component<'_>> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir if matches!(parts.last(), Some(Component::Normal(_))) => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.iter().collect()
}

/// A directory relative to the root, written with `/`, from a directory and a member of it.
pub fn member(dir: &str, module: &str) -> String {
    normalize(&Path::new(dir).join(module)).to_string_lossy().replace('\\', "/")
}

/// The member directories of a workspace: `dir/*` lists the children that hold the marker file,
/// any other pattern is one directory that must hold it.
pub fn workspace_members(root: &Path, dir: &str, patterns: &[String], marker: &str) -> Vec<String> {
    let mut members = Vec::new();
    for pattern in patterns {
        match pattern.strip_suffix("/*") {
            Some(parent) => members.extend(children(root, dir, parent, marker)),
            None if root.join(relative(dir, pattern)).join(marker).is_file() => members.push(relative(dir, pattern)),
            None => {}
        }
    }
    members
}

fn children(root: &Path, dir: &str, parent: &str, marker: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root.join(relative(dir, parent))) else { return Vec::new() };
    let mut found: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().join(marker).is_file())
        .map(|entry| relative(dir, &format!("{parent}/{}", entry.file_name().to_string_lossy())))
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_join_normalize_and_count_lines() {
        assert_eq!(relative("", "pom.xml"), "pom.xml");
        assert_eq!(relative("a/b", "pom.xml"), "a/b/pom.xml");
        assert_eq!(member("app", "../lib"), "lib");
        assert_eq!(member("", "./core/"), "core");
        assert_eq!(member("a", "b/../c"), "a/c");
        assert_eq!(normalize(Path::new("/x/./y/../z")), PathBuf::from("/x/z"));
        assert_eq!((line_of("a\nb\nc", "c"), line_of("a", "z"), line_at("a\nb", 2)), (3, 0, 2));
        assert!(read(Path::new("/definitely/missing"), "x").is_err());
    }

    #[test]
    fn workspace_patterns_name_directories_that_hold_the_marker() {
        let root = std::env::temp_dir().join(format!("ward-members-{}", std::process::id()));
        for member in ["pkgs/b", "pkgs/a", "pkgs/none", "single"] {
            assert!(std::fs::create_dir_all(root.join(member)).is_ok());
        }
        for member in ["pkgs/b", "pkgs/a", "single"] {
            assert!(std::fs::write(root.join(member).join("package.json"), "{}").is_ok());
        }
        let patterns = ["pkgs/*", "single", "absent", "gone/*"].map(str::to_owned);
        assert_eq!(workspace_members(&root, "", &patterns, "package.json"), ["pkgs/a", "pkgs/b", "single"]);
        assert_eq!(workspace_members(&root, "pkgs", &["a".to_owned()], "package.json"), ["pkgs/a"]);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}
