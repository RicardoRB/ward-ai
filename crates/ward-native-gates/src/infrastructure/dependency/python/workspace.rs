//! The members of a uv workspace: the directories under the root that `tool.uv.workspace` selects.

use ward_analysis_engine::domain::rule::exclude_glob;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

/// The deepest folder looked at below the root, as the project detection does.
const MAX_SEARCH_DEPTH: usize = 4;

/// The member directories, sorted by path; empty when the root has no `pyproject.toml`.
pub fn members(root: &Path) -> Vec<PathBuf> {
    let Some(pyproject) = pyproject(root) else { return Vec::new() };
    let include = globs(&pyproject, "members");
    let exclude = globs(&pyproject, "exclude");
    let mut found = Vec::new();
    collect(root, 1, &mut |dir| {
        if dir.join("pyproject.toml").is_file() && matches(&include, root, dir) && !matches(&exclude, root, dir) {
            found.push(dir.to_path_buf());
        }
    });
    found.sort_by_key(|dir| dir.to_string_lossy().into_owned());
    found
}

fn collect(dir: &Path, depth: usize, visit: &mut dyn FnMut(&Path)) {
    if depth > MAX_SEARCH_DEPTH {
        return;
    }
    let Ok(listed) = std::fs::read_dir(dir) else { return };
    for entry in listed.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            visit(&path);
            collect(&path, depth + 1, visit);
        }
    }
}

fn pyproject(root: &Path) -> Option<Table> {
    std::fs::read_to_string(root.join("pyproject.toml")).ok()?.parse().ok().or_else(|| Some(Table::new()))
}

fn globs(pyproject: &Table, key: &str) -> Vec<String> {
    let workspace = pyproject.get("tool").and_then(Value::as_table).and_then(|tool| tool.get("uv")).and_then(Value::as_table).and_then(|uv| uv.get("workspace")).and_then(Value::as_table);
    workspace.and_then(|table| table.get(key)).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}

fn matches(patterns: &[String], root: &Path, candidate: &Path) -> bool {
    let relative = candidate.strip_prefix(root).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    patterns.iter().map(|pattern| pattern.strip_prefix("./").unwrap_or(pattern).trim_end_matches('/')).any(|glob| exclude_glob(glob).is_ok_and(|regex| regex.is_match(&relative)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn workspace(files: &[(&str, &str)]) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-uvws-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&root);
        for (name, content) in files {
            fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            fs::write(root.join(name), content).unwrap();
        }
        root
    }

    fn found(files: &[(&str, &str)]) -> Vec<String> {
        let root = workspace(files);
        let names = members(&root).iter().map(|dir| dir.strip_prefix(&root).unwrap().to_string_lossy().into_owned()).collect();
        let _ = fs::remove_dir_all(&root);
        names
    }

    #[test]
    fn members_are_selected_by_glob_minus_excludes_and_need_a_pyproject() {
        let root = "[tool.uv.workspace]\nmembers = [\"./packages/*\", \"tools/x/\"]\nexclude = [\"packages/old\"]\n";
        let files = [("pyproject.toml", root), ("packages/a/pyproject.toml", ""), ("packages/old/pyproject.toml", ""), ("packages/none/readme", ""), ("tools/x/pyproject.toml", ""), ("other/pyproject.toml", "")];
        assert_eq!(found(&files), ["packages/a", "tools/x"]);
    }

    #[test]
    fn a_root_without_a_workspace_or_a_manifest_has_no_members() {
        assert!(found(&[("pyproject.toml", "[project]\nname = \"x\"\n"), ("a/pyproject.toml", "")]).is_empty());
        assert!(found(&[("a/pyproject.toml", "")]).is_empty());
        assert!(found(&[("pyproject.toml", "[["), ("a/pyproject.toml", "")]).is_empty());
    }

    #[test]
    fn folders_deeper_than_the_search_depth_are_not_members() {
        let root = "[tool.uv.workspace]\nmembers = [\"**\"]\n";
        assert_eq!(found(&[("pyproject.toml", root), ("a/b/c/d/pyproject.toml", ""), ("a/b/c/d/e/pyproject.toml", "")]), ["a/b/c/d"]);
    }
}
