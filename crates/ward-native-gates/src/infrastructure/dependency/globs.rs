//! The workspace globs of `package.json`, `pnpm-workspace.yaml` and `pyproject.toml`.

use std::path::Path;
use ward_analysis_engine::domain::rule::exclude_glob;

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
    fn a_glob_matches_the_folder_relative_to_the_root() {
        assert!(globs(&["packages/*"], "/r/packages/a"));
        assert!(!globs(&["packages/*"], "/r/packages/a/b"));
        assert!(globs(&["./apps/**", "x/"], "/r/apps/a/b"));
        assert!(globs(&["x/"], "/r/x"));
        assert!(!globs(&["**"], "/r"));
        assert!(!globs(&["[a]"], "/r/a"));
    }
}
