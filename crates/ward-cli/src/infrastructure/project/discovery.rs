//! The projects nested below a project root. shortcut: only Python projects are found, as
//! `FileSystemProjectInspection` detects only those; the other toolchains join with their
//! detection ports.

use crate::domain::project::{Project, ProjectDiscovery};
use crate::infrastructure::project::python;
use std::path::{Path, PathBuf};

/// The deepest folder looked at below the root, as the 0.12.x scan.
const MAX_DEPTH: usize = 4;
const SKIPPED: [&str; 8] = ["node_modules", "target", "build", "dist", "out", "Pods", "Carthage", "DerivedData"];

#[derive(Default)]
pub struct FileSystemProjectDiscovery;

impl ProjectDiscovery for FileSystemProjectDiscovery {
    fn nested(&self, root: &Path) -> Vec<Project> {
        let mut found = Vec::new();
        collect(root, 1, &mut found);
        found.sort_by(|left: &Project, right: &Project| left.root.cmp(&right.root));
        found
    }
}

fn collect(dir: &Path, depth: usize, found: &mut Vec<Project>) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(listed) = std::fs::read_dir(dir) else { return };
    let folders: Vec<PathBuf> = listed.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_dir() && !skipped(path)).collect();
    for folder in folders {
        found.extend(python::project_at(&folder));
        collect(&folder, depth + 1, found);
    }
}

fn skipped(dir: &Path) -> bool {
    let name = dir.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    name.starts_with('.') || SKIPPED.contains(&name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn python_projects_below_the_root_are_found_but_not_the_root_or_skipped_folders() {
        let root = std::env::temp_dir().join(format!("ward-discovery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for dir in ["a/deep/er/est/too", "b", "node_modules/x", ".venv/y", "c"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        for marker in ["pyproject.toml", "a/pyproject.toml", "b/setup.py", "node_modules/x/pyproject.toml", ".venv/y/pyproject.toml", "a/deep/er/est/too/pyproject.toml"] {
            fs::write(root.join(marker), "").unwrap();
        }
        let names: Vec<String> = FileSystemProjectDiscovery.nested(&root).iter().map(|project| project.root.strip_prefix(&root).unwrap().to_string_lossy().into_owned()).collect();
        let _ = fs::remove_dir_all(&root);
        assert_eq!(names, ["a", "b"]);
    }
}
