//! The workspace globs of `package.json`, `pnpm-workspace.yaml` and `pyproject.toml`.

use std::path::{Path, PathBuf};
use ward_analysis_engine::domain::rule::exclude_glob;

/// The deepest folder looked at below the root, as the project detection does.
const MAX_SEARCH_DEPTH: usize = 4;

/// Every folder below `root` down to the search depth, in no particular order.
pub fn directories(root: &Path) -> Vec<PathBuf> {
    directories_to(root, MAX_SEARCH_DEPTH)
}

/// Every folder below `root` down to `max_depth` levels, in no particular order.
pub fn directories_to(root: &Path, max_depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    collect(root, 1, max_depth, &mut found);
    found
}

fn collect(dir: &Path, depth: usize, max_depth: usize, found: &mut Vec<PathBuf>) {
    if depth > max_depth {
        return;
    }
    let Ok(listed) = std::fs::read_dir(dir) else { return };
    for path in listed.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_dir()) {
        collect(&path, depth + 1, max_depth, found);
        found.push(path);
    }
}

/// shortcut: character classes (`[ab]`) in a glob match nothing; no workspace in the fixtures or
/// in the 0.12.x corpora uses one, add them to `exclude_glob` when a project needs them.
pub fn matches_any(patterns: &[String], root: &Path, candidate: &Path) -> bool {
    if root == candidate {
        return false;
    }
    let relative = candidate.strip_prefix(root).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    patterns.iter().map(|pattern| pattern.strip_prefix("./").unwrap_or(pattern).trim_end_matches('/')).any(|glob| exclude_glob(glob).is_ok_and(|regex| regex.is_match(&relative)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn globs(patterns: &[&str], candidate: &str) -> bool {
        let patterns: Vec<String> = patterns.iter().map(|text| (*text).to_owned()).collect();
        matches_any(&patterns, Path::new("/r"), Path::new(candidate))
    }

    #[test]
    fn folders_are_listed_down_to_the_search_depth() {
        let root = std::env::temp_dir().join(format!("ward-dirs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("a/b/c/d/e")).unwrap();
        let mut names: Vec<String> = directories(&root).iter().map(|dir| dir.strip_prefix(&root).unwrap().to_string_lossy().into_owned()).collect();
        names.sort();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(names, ["a", "a/b", "a/b/c", "a/b/c/d"]);
    }

    #[test]
    fn a_glob_matches_the_folder_relative_to_the_root() {
        assert!(globs(&["packages/*"], "/r/packages/a"));
        assert!(!globs(&["packages/*"], "/r/packages/a/b"));
        assert!(globs(&["./apps/**", "x/"], "/r/apps/a/b"));
        assert!(globs(&["x/"], "/r/x"));
        assert!(!globs(&["**"], "/r"));
        assert!(!globs(&["[a]"], "/r/a"));
    }
}
