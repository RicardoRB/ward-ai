//! The members of a Node workspace: folders under the root that `workspaces` in `package.json` or
//! `packages` in `pnpm-workspace.yaml` select.

use crate::infrastructure::dependency::globs::matches_any;
use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The deepest folder looked at below the root, as the project detection does.
const MAX_SEARCH_DEPTH: usize = 4;
const OTHER_BUILD_FILES: [&str; 11] = ["pom.xml", "build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts", "pyproject.toml", "setup.py", "setup.cfg", "Cargo.toml", "go.mod", "Package.swift"];

static LIST_ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*-\s*(.+?)\s*$").expect("list item pattern"));
static TOP_LEVEL_KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\S.*:.*$").expect("key pattern"));

/// The member folders, sorted by path; empty when no workspace pattern is declared.
pub fn members(root: &Path) -> Vec<PathBuf> {
    let patterns = patterns(root);
    if patterns.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    walk(root, 1, &mut |dir| {
        if !dir.to_string_lossy().contains("node_modules") && !has_other_build_file(dir) && matches_any(&patterns, root, dir) && has_project_file(dir) {
            found.push(dir.to_path_buf());
        }
    });
    found.sort_by_key(|dir| dir.to_string_lossy().into_owned());
    found
}

fn walk(dir: &Path, depth: usize, visit: &mut dyn FnMut(&Path)) {
    if depth > MAX_SEARCH_DEPTH {
        return;
    }
    let Ok(listed) = std::fs::read_dir(dir) else { return };
    for path in listed.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_dir()) {
        visit(&path);
        walk(&path, depth + 1, visit);
    }
}

fn has_other_build_file(dir: &Path) -> bool {
    OTHER_BUILD_FILES.iter().any(|file| dir.join(file).is_file())
}

fn has_project_file(dir: &Path) -> bool {
    dir.join("package.json").is_file() || dir.join("tsconfig.json").is_file()
}

fn patterns(root: &Path) -> Vec<String> {
    let manifest: Value = std::fs::read_to_string(root.join("package.json")).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
    let workspaces = manifest.get("workspaces");
    let listed = workspaces.and_then(|value| value.get("packages")).or(workspaces);
    let mut patterns: Vec<String> = listed.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    patterns.extend(pnpm_patterns(root));
    patterns.retain(|pattern| !pattern.starts_with('!'));
    patterns
}

fn pnpm_patterns(root: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(root.join("pnpm-workspace.yaml")) else { return Vec::new() };
    let mut patterns = Vec::new();
    let mut in_packages = false;
    for line in text.lines() {
        if TOP_LEVEL_KEY.is_match(line) {
            in_packages = line.starts_with("packages:");
        } else if let (true, Some(item)) = (in_packages, LIST_ITEM.captures(line)) {
            patterns.push(item[1].trim_matches(|c| c == '\'' || c == '"').to_owned());
        }
    }
    patterns
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn found(files: &[(&str, &str)]) -> Vec<String> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-nodews-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&root);
        for (name, content) in files {
            fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            fs::write(root.join(name), content).unwrap();
        }
        let names = members(&root).iter().map(|dir| dir.strip_prefix(&root).unwrap().to_string_lossy().into_owned()).collect();
        let _ = fs::remove_dir_all(&root);
        names
    }

    #[test]
    fn package_json_workspaces_select_folders_with_a_project_file_and_negations_are_dropped() {
        let root = r#"{"workspaces":["packages/*","!packages/skip"]}"#;
        let files = [("package.json", root), ("packages/a/package.json", "{}"), ("packages/b/tsconfig.json", "{}"), ("packages/c/readme", ""), ("packages/skip/package.json", "{}"), ("packages/j/package.json", "{}"), ("packages/j/pom.xml", ""), ("packages/node_modules/x/package.json", "{}")];
        assert_eq!(found(&files), ["packages/a", "packages/b", "packages/skip"]);
    }

    #[test]
    fn the_packages_form_and_the_pnpm_file_are_read_too() {
        assert_eq!(found(&[("package.json", r#"{"workspaces":{"packages":["a"]}}"#), ("a/package.json", "{}")]), ["a"]);
        let yaml = "packages:\n  - 'pk/*'\n  - \"!pk/x\"\n  - other\nnoise:\n  - skipped\n";
        assert_eq!(found(&[("package.json", "{}"), ("pnpm-workspace.yaml", yaml), ("pk/a/package.json", "{}"), ("other/package.json", "{}"), ("skipped/package.json", "{}")]), ["other", "pk/a"]);
    }

    #[test]
    fn no_patterns_or_no_manifest_mean_no_members() {
        assert!(found(&[("package.json", "{}"), ("a/package.json", "{}")]).is_empty());
        assert!(found(&[("a/package.json", "{}")]).is_empty());
        assert!(found(&[("package.json", "not json"), ("a/package.json", "{}")]).is_empty());
    }
}
