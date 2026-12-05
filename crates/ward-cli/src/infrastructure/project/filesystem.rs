//! Finds the project of a directory: a Python build file, or a `ward.toml` with no manifest.
//! shortcut: other toolchains (Maven, Gradle, Node, Cargo, Swift, ...) are not detected yet and
//! their projects read as sources-only, upgrade with the matching detection ports of the epic.

use crate::domain::project::{BuildTool, Framework, Language, Project, ProjectInspection};
use crate::infrastructure::project::python;
use std::path::{Path, PathBuf};

const WARD_TOML: &str = "ward.toml";
const GIT: &str = ".git";

#[derive(Default)]
pub struct FileSystemProjectInspection;

impl ProjectInspection for FileSystemProjectInspection {
    fn detect(&self, start: &Path) -> Option<Project> {
        let absolute = std::path::absolute(start).ok()?;
        let from = crate::domain::paths::normalize(&absolute);
        let limit = search_limit(&from);
        from.ancestors()
            .scan(false, |done, dir| {
                let reached = *done;
                *done = limit.as_deref() == Some(dir);
                (!reached).then_some(dir)
            })
            .find_map(detected_at)
    }
}

/// The directory of a `ward.toml` at the start, else the Git top-level above it.
fn search_limit(start: &Path) -> Option<PathBuf> {
    if start.join(WARD_TOML).is_file() {
        return Some(start.to_path_buf());
    }
    start.ancestors().find(|dir| dir.join(GIT).exists()).map(Path::to_path_buf)
}

fn detected_at(dir: &Path) -> Option<Project> {
    python::project_at(dir).or_else(|| sources_only(dir))
}

/// The project of a directory with `ward.toml` and no manifest: no build tool, Java by default.
fn sources_only(dir: &Path) -> Option<Project> {
    dir.join(WARD_TOML).is_file().then(|| Project::new(dir.to_path_buf(), Language::Java, BuildTool::None, Framework::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp(label: &str) -> PathBuf {
        let dir = fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("ward-cli-{label}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_directory_with_ward_toml_and_no_manifest_is_a_sources_only_project() {
        let dir = temp("sources");
        fs::write(dir.join("ward.toml"), "version = 2").unwrap();
        let project = FileSystemProjectInspection.detect(&dir).unwrap();
        assert_eq!((project.root, project.language, project.build_tool), (dir.clone(), Language::Java, BuildTool::None));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_python_build_file_makes_a_python_project_found_from_a_subdirectory() {
        let dir = temp("python");
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::create_dir_all(dir.join("src/pkg")).unwrap();
        fs::write(dir.join("pyproject.toml"), "[project]\nname = \"x\"\n").unwrap();
        let project = FileSystemProjectInspection.detect(&dir.join("src/pkg")).unwrap();
        assert_eq!((project.root, project.language, project.build_tool), (dir.clone(), Language::Python, BuildTool::Pip));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_search_stops_at_the_repository_root_and_at_a_ward_toml() {
        let outer = temp("outer");
        fs::write(outer.join("pyproject.toml"), "").unwrap();
        let repo = outer.join("repo");
        fs::create_dir_all(repo.join(".git")).unwrap();
        assert!(FileSystemProjectInspection.detect(&repo).is_none());
        let nested = repo.join("app");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("ward.toml"), "version = 2").unwrap();
        let project = FileSystemProjectInspection.detect(&nested).unwrap();
        assert_eq!(project.root, nested);
        fs::remove_dir_all(outer).unwrap();
    }

    #[test]
    fn a_missing_directory_has_no_project() {
        assert!(FileSystemProjectInspection.detect(Path::new("/nonexistent-ward-cli-dir")).is_none());
    }
}
