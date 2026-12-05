//! Lexical path handling without the file system.

use std::path::{Component, Path, PathBuf};

/// The path with `.` and `..` resolved by name, joined with `/`.
pub fn normalize_slashes(path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut rooted = false;
    for component in path.components() {
        match component {
            Component::RootDir => rooted = true,
            Component::ParentDir => {
                if parts.last().is_some_and(|last| last != "..") {
                    parts.pop();
                } else if !rooted {
                    parts.push("..".to_owned());
                }
            }
            Component::Normal(name) => parts.push(name.to_string_lossy().into_owned()),
            Component::CurDir | Component::Prefix(_) => {}
        }
    }
    format!("{}{}", if rooted { "/" } else { "" }, parts.join("/"))
}

/// The `.` and `..` of a path resolved by name, as `Path.normalize` does.
pub fn normalized(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                if !result.pop() {
                    result.push("..");
                }
            }
            Component::CurDir => {}
            other => result.push(other),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_in_paths_resolve_by_name() {
        assert_eq!(normalized(Path::new("/a/./b/../c")), PathBuf::from("/a/c"));
        assert_eq!(normalized(Path::new("../a")), PathBuf::from("../a"));
    }

    #[test]
    fn dots_are_resolved_and_roots_are_kept() {
        assert_eq!(normalize_slashes(Path::new("a/./b/../c")), "a/c");
        assert_eq!(normalize_slashes(Path::new("/p/x/../y")), "/p/y");
        assert_eq!(normalize_slashes(Path::new("../a")), "../a");
        assert_eq!(normalize_slashes(Path::new("/..")), "/");
    }
}
