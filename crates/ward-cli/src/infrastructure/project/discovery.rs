//! The projects nested below a project root, found with the detection of every toolchain.

use super::filesystem::{in_repository, project_in, projects_below, scan};
use crate::domain::paths;
use crate::domain::project::{DiscoveredProject, Project, ProjectDiscovery};
use std::path::Path;

#[derive(Default)]
pub struct FileSystemProjectDiscovery;

impl ProjectDiscovery for FileSystemProjectDiscovery {
    /// The projects at most four folders below `root`, not `root` itself and not the modules of
    /// another project.
    fn nested(&self, root: &Path) -> Vec<Project> {
        projects_below(root).into_iter().filter(|project| project.root != root).collect()
    }

    fn own_language_members(&self, root: &Path) -> Vec<Project> {
        super::node::own_language_member_directories(root).iter().filter_map(|dir| project_in(dir)).collect()
    }

    /// Scans from the nearest directory above `start` with `.git` or `pom.xml`, else `start`.
    fn discover(&self, start: &Path) -> Vec<DiscoveredProject> {
        let from = paths::normalize(&std::path::absolute(start).unwrap_or_else(|_| start.to_path_buf()));
        let root = from.ancestors().find(|dir| dir.join(".git").exists() || dir.join("pom.xml").exists()).unwrap_or(&from).to_path_buf();
        let (candidates, kept) = scan(&root);
        kept.iter()
            .map(|project| DiscoveredProject { project: in_repository(project.clone()), module_count: module_count(project, &candidates, &kept) })
            .collect()
    }
}

/// The grouped modules whose nearest kept project is `project`.
fn module_count(project: &Project, candidates: &[Project], kept: &[Project]) -> usize {
    candidates
        .iter()
        .filter(|candidate| !kept.contains(candidate))
        .filter(|candidate| owner(candidate, kept) == Some(project))
        .count()
}

fn owner<'a>(module: &Project, kept: &'a [Project]) -> Option<&'a Project> {
    // Java keeps the first of equal maxima, `max_by_key` the last.
    kept.iter().filter(|project| module.root.starts_with(&project.root)).rev().max_by_key(|project| project.root.components().count())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn projects_of_every_toolchain_below_the_root_are_found_but_not_the_root_or_skipped_folders() {
        let root = std::env::temp_dir().join(format!("ward-discovery-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        for dir in ["a/deep/er/est/too", "b", "node_modules/x", ".venv/y", "c", "d"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        for marker in ["pyproject.toml", "a/pyproject.toml", "b/setup.py", "node_modules/x/pyproject.toml", ".venv/y/pyproject.toml", "a/deep/er/est/too/pyproject.toml", "c/Cargo.toml", "d/package.json"] {
            fs::write(root.join(marker), "").unwrap();
        }
        let names: Vec<String> = FileSystemProjectDiscovery.nested(&root).iter().map(|project| project.root.strip_prefix(&root).unwrap().to_string_lossy().into_owned()).collect();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        assert_eq!(names, ["a", "b", "c", "d"]);
    }
}
