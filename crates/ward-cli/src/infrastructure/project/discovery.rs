//! The projects nested below a project root, found with the detection of every toolchain.

use super::filesystem::projects_below;
use crate::domain::project::{Project, ProjectDiscovery};
use std::path::Path;

#[derive(Default)]
pub struct FileSystemProjectDiscovery;

impl ProjectDiscovery for FileSystemProjectDiscovery {
    /// The projects at most four folders below `root`, not `root` itself and not the modules of
    /// another project.
    fn nested(&self, root: &Path) -> Vec<Project> {
        projects_below(root).into_iter().filter(|project| project.root != root).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn projects_of_every_toolchain_below_the_root_are_found_but_not_the_root_or_skipped_folders() {
        let root = std::env::temp_dir().join(format!("ward-discovery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for dir in ["a/deep/er/est/too", "b", "node_modules/x", ".venv/y", "c", "d"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        for marker in ["pyproject.toml", "a/pyproject.toml", "b/setup.py", "node_modules/x/pyproject.toml", ".venv/y/pyproject.toml", "a/deep/er/est/too/pyproject.toml", "c/Cargo.toml", "d/package.json"] {
            fs::write(root.join(marker), "").unwrap();
        }
        let names: Vec<String> = FileSystemProjectDiscovery.nested(&root).iter().map(|project| project.root.strip_prefix(&root).unwrap().to_string_lossy().into_owned()).collect();
        let _ = fs::remove_dir_all(&root);
        assert_eq!(names, ["a", "b", "c", "d"]);
    }
}
