//! Where the lockfile of a project sits: in its root, or in a workspace root above it.

use crate::domain::project::Project;
use std::path::{Component, Path, PathBuf};

/// The nearest folder from the project root up to the repository root that holds one of `names`,
/// or the project root when none does.
pub fn root_with(project: &Project, names: &[&str]) -> PathBuf {
    let mut dir = Some(project.root.as_path());
    while let Some(current) = dir.filter(|current| current.starts_with(&project.repository_root)) {
        if names.iter().any(|name| current.join(name).is_file()) {
            return current.to_path_buf();
        }
        dir = current.parent();
    }
    project.root.clone()
}

/// The Git top-level that holds `root` (the nearest folder with a `.git`), or `root` itself
/// outside a repository.
pub fn repository_root(root: &Path) -> PathBuf {
    root.ancestors().find(|dir| dir.join(".git").exists()).unwrap_or(root).to_path_buf()
}

/// `file` relative to `base` with `/` separators, `../` for a file above it (as `Path.relativize`).
pub fn relative(base: &Path, file: &Path) -> String {
    let common = base.components().zip(file.components()).take_while(|(left, right)| left == right).count();
    let ups = base.components().count() - common;
    let rest: Vec<String> = file.components().skip(common).filter_map(name).collect();
    std::iter::repeat_n("..".to_owned(), ups).chain(rest).collect::<Vec<_>>().join("/")
}

fn name(component: Component<'_>) -> Option<String> {
    Some(component.as_os_str().to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::BuildTool;

    fn scratch(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-lockfiles-{label}-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("clean");
        }
        std::fs::create_dir_all(dir.join("repo/apps/web")).unwrap();
        dir
    }

    #[test]
    fn the_nearest_folder_with_a_lockfile_wins_and_stops_at_the_repository_root() {
        let dir = scratch("walk");
        let repo = dir.join("repo");
        std::fs::write(dir.join("uv.lock"), "").unwrap();
        let mut project = Project::new(repo.join("apps/web"), BuildTool::Uv, false);
        project.repository_root = repo.clone();
        assert_eq!(root_with(&project, &["uv.lock"]), repo.join("apps/web"));
        std::fs::write(repo.join("uv.lock"), "").unwrap();
        assert_eq!(root_with(&project, &["uv.lock"]), repo);
        std::fs::write(repo.join("apps/web/uv.lock"), "").unwrap();
        assert_eq!(root_with(&project, &["uv.lock"]), repo.join("apps/web"));
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn the_repository_root_is_the_nearest_git_folder_or_the_project_itself() {
        let dir = scratch("git");
        let nested = dir.join("repo/apps/web");
        assert_eq!(repository_root(&nested), nested);
        std::fs::create_dir(dir.join("repo/.git")).unwrap();
        assert_eq!(repository_root(&nested), dir.join("repo"));
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn paths_are_relative_with_up_steps() {
        assert_eq!(relative(Path::new("/r/a/b"), Path::new("/r/uv.lock")), "../../uv.lock");
        assert_eq!(relative(Path::new("/r"), Path::new("/r/a/uv.lock")), "a/uv.lock");
        assert_eq!(relative(Path::new("/r"), Path::new("/r")), "");
    }
}
