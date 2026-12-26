//! A TypeScript or JavaScript project's manager, framework, workspace and Node version, from files.
//! shortcut: the first number of an `engines.node` range is the version, not a semver range parse,
//! as in 0.12.x; upgrade if a real range gives a wrong lower bound. `pnpm-workspace.yaml` is read by
//! line, not as YAML.

use super::globs;
use super::walk::MAX_SEARCH_DEPTH;
use crate::domain::project::{BuildTool, Framework, Language, Project, TaskRunner};
use serde_json::Value;
use ward_native_gates::infrastructure::dependency::node::workspace_patterns;
use std::fs;
use std::path::Path;

pub const PACKAGE_JSON: &str = "package.json";
pub const TSCONFIG: &str = "tsconfig.json";
const TURBO_JSON: &str = "turbo.json";
const DEFAULT_NODE_VERSION: &str = "24";
/// Lock files in precedence order; Bun first because migrated projects keep stale npm locks.
const LOCK_FILES: [(&str, BuildTool); 5] = [
    ("bun.lock", BuildTool::Bun),
    ("bun.lockb", BuildTool::Bun),
    ("pnpm-lock.yaml", BuildTool::Pnpm),
    ("yarn.lock", BuildTool::Yarn),
    ("package-lock.json", BuildTool::Npm),
];
/// Framework packages in precedence order: one framework per project.
const FRAMEWORKS: [(Framework, &[&str]); 8] = [
    (Framework::Astro, &["astro"]),
    (Framework::Svelte, &["svelte", "@sveltejs/kit"]),
    (Framework::Vue, &["vue", "nuxt"]),
    (Framework::Angular, &["@angular/core"]),
    (Framework::Next, &["next"]),
    (Framework::Nest, &["@nestjs/core"]),
    (Framework::Fastify, &["fastify"]),
    (Framework::Express, &["express"]),
];
/// Build files of other languages: a package that has one is that language's project.
const OTHER_BUILD_FILES: [&str; 11] = [
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "pyproject.toml",
    "setup.py",
    "setup.cfg",
    "Cargo.toml",
    "go.mod",
    "Package.swift",
];

/// The Node project at `dir`, which holds `tsconfig.json` or `package.json`.
pub fn project_at(dir: &Path) -> Project {
    let manifest = manifest(dir);
    let language = if dir.join(TSCONFIG).is_file() || has_typescript_member(dir) { Language::TypeScript } else { Language::JavaScript };
    Project {
        framework: framework(&manifest),
        language_version: version(dir, &manifest),
        task_runner: if dir.join(TURBO_JSON).is_file() { TaskRunner::Turbo } else { TaskRunner::None },
        ..Project::new(dir.to_path_buf(), language, manager(dir, &manifest), Framework::None)
    }
}

/// `package.json` decoded leniently: a missing, unreadable or malformed file is an empty object.
fn manifest(dir: &Path) -> Value {
    fs::read_to_string(dir.join(PACKAGE_JSON))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()))
}

/// The framework of the declared packages only; file names never decide.
fn framework(manifest: &Value) -> Framework {
    let declared = |name: &str| ["dependencies", "devDependencies"].iter().any(|field| manifest.get(field).and_then(Value::as_object).is_some_and(|packages| packages.contains_key(name)));
    FRAMEWORKS.iter().find(|(_, names)| names.iter().any(|name| declared(name))).map_or(Framework::None, |(framework, _)| *framework)
}

fn manager(dir: &Path, manifest: &Value) -> BuildTool {
    let declared = manifest.get("packageManager").and_then(Value::as_str).map(|text| text.split('@').next().unwrap_or(text)).and_then(|name| match name {
        "npm" => Some(BuildTool::Npm),
        "pnpm" => Some(BuildTool::Pnpm),
        "yarn" => Some(BuildTool::Yarn),
        "bun" => Some(BuildTool::Bun),
        _ => None,
    });
    declared.or_else(|| LOCK_FILES.iter().find(|(lock, _)| dir.join(lock).is_file()).map(|(_, tool)| *tool)).unwrap_or(BuildTool::Npm)
}

fn version(dir: &Path, manifest: &Value) -> String {
    version_file(dir, ".nvmrc")
        .or_else(|| version_file(dir, ".node-version"))
        .or_else(|| engines_version(manifest))
        .unwrap_or_else(|| DEFAULT_NODE_VERSION.to_owned())
}

/// A version file holds a version such as `v20.11.1`; aliases like `lts/*` fall through.
fn version_file(dir: &Path, name: &str) -> Option<String> {
    let text = fs::read_to_string(dir.join(name)).ok()?;
    let digits = text.trim().strip_prefix('v').unwrap_or(text.trim());
    let major: String = digits.chars().take_while(char::is_ascii_digit).collect();
    (!major.is_empty()).then_some(major)
}

fn engines_version(manifest: &Value) -> Option<String> {
    let range = manifest.get("engines")?.get("node")?.as_str()?;
    let start = range.find(|c: char| c.is_ascii_digit())?;
    Some(range[start..].chars().take_while(char::is_ascii_digit).collect())
}

/// Whether the workspace patterns of `root` match `candidate`.
pub fn lists_by_pattern(root: &Path, candidate: &Path) -> bool {
    globs::matches_any(&workspace_patterns(root), root, candidate)
}

/// The members of `root`'s workspace that hold another language's build file, sorted: each is that
/// language's project, which init configures on its own.
pub fn own_language_member_directories(root: &Path) -> Vec<std::path::PathBuf> {
    let patterns = workspace_patterns(root);
    if patterns.is_empty() {
        return Vec::new();
    }
    let mut dirs = Vec::new();
    walk(root, MAX_SEARCH_DEPTH, &mut dirs);
    dirs.retain(|dir| !dir.to_string_lossy().contains("node_modules") && has_other_build_file(dir) && globs::matches_any(&patterns, root, dir) && has_project_file(dir));
    dirs.sort();
    dirs
}

/// Whether `candidate` is a workspace member of `root`: a package that no other language builds.
pub fn is_member(root: &Path, candidate: &Path) -> bool {
    has_project_file(candidate) && !has_other_build_file(candidate) && lists_by_pattern(root, candidate)
}

fn has_project_file(dir: &Path) -> bool {
    dir.join(PACKAGE_JSON).is_file() || dir.join(TSCONFIG).is_file()
}

fn has_other_build_file(dir: &Path) -> bool {
    OTHER_BUILD_FILES.iter().any(|file| dir.join(file).is_file())
}

/// Whether a directory matched by the workspace patterns has `tsconfig.json`.
fn has_typescript_member(root: &Path) -> bool {
    let patterns = workspace_patterns(root);
    if patterns.is_empty() {
        return false;
    }
    let mut dirs = Vec::new();
    walk(root, MAX_SEARCH_DEPTH, &mut dirs);
    dirs.iter().any(|dir| dir.join(TSCONFIG).is_file() && !dir.to_string_lossy().contains("node_modules") && globs::matches_any(&patterns, root, dir))
}

/// Every directory at most `depth` below `dir`, whatever its name, as `Files.walk` lists them.
fn walk(dir: &Path, depth: usize, found: &mut Vec<std::path::PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())) {
        found.push(entry.path());
        walk(&entry.path(), depth - 1, found);
    }
}

/// Whether a JavaScript or TypeScript source sits below `root`, outside dependencies, build output,
/// coverage, projects of other build tools and packages that are not workspace members; a tool
/// config at the root does not count.
pub fn has_sources(root: &Path) -> bool {
    let found = sources_below(root, root, 1);
    log::info!("event=node-sources outcome={}", if found { "found" } else { "none" });
    found
}

fn sources_below(root: &Path, dir: &Path, depth: usize) -> bool {
    let Ok(entries) = fs::read_dir(dir) else { return false };
    entries.flatten().any(|entry| {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        match entry.file_type() {
            Ok(kind) if kind.is_file() => is_source(&name, dir == root),
            Ok(kind) if kind.is_dir() && depth < MAX_SEARCH_DEPTH => !skipped_source_dir(root, &path, &name) && sources_below(root, &path, depth + 1),
            _ => false,
        }
    })
}

fn is_source(name: &str, at_root: bool) -> bool {
    let Some((stem, extension)) = name.rsplit_once('.') else { return false };
    ["js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts"].contains(&extension) && !(at_root && stem.ends_with(".config") && !["jsx", "tsx"].contains(&extension))
}

fn skipped_source_dir(root: &Path, dir: &Path, name: &str) -> bool {
    super::walk::skipped(name) || name == "coverage" || has_other_build_file(dir) || dir.join(PACKAGE_JSON).is_file() && !is_member(root, dir)
}

/// Every workspace member directory of `root`, sorted: a package the patterns list that no other
/// language builds, outside `node_modules`.
pub fn workspace_members(root: &Path) -> Vec<std::path::PathBuf> {
    let patterns = workspace_patterns(root);
    if patterns.is_empty() {
        return Vec::new();
    }
    let mut dirs = Vec::new();
    walk(root, MAX_SEARCH_DEPTH, &mut dirs);
    dirs.retain(|dir| !dir.to_string_lossy().contains("node_modules") && has_project_file(dir) && !has_other_build_file(dir) && globs::matches_any(&patterns, root, dir));
    dirs.sort();
    dirs
}

/// The workspace members of a Turborepo root that init plans for, sorted: packages the patterns
/// list whose sources sit in a folder below the member, not in its own root.
pub fn planned_members(root: &Path) -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    walk(root, MAX_SEARCH_DEPTH, &mut dirs);
    dirs.retain(|dir| !dir.to_string_lossy().contains("node_modules") && is_member(root, dir) && has_source_tree(dir));
    dirs.sort();
    dirs
}

fn has_source_tree(member: &Path) -> bool {
    let Ok(entries) = fs::read_dir(member) else { return false };
    entries.flatten().any(|entry| {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        entry.file_type().is_ok_and(|kind| kind.is_dir()) && !skipped_source_dir(member, &path, &name) && sources_below(member, &path, 2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A workspace whose root lists `packages/*`, with the given files below a fresh temp folder.
    fn workspace(name: &str, files: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("ward-node-{name}-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).unwrap();
        }
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(PACKAGE_JSON), "{\"workspaces\":[\"packages/*\"]}").unwrap();
        for file in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "{}").unwrap();
        }
        root
    }

    #[test]
    fn a_project_is_typescript_when_its_root_or_one_of_its_workspace_members_has_a_tsconfig() {
        let member = workspace("ts-member", &["packages/a/tsconfig.json", "packages/b/package.json"]);
        assert_eq!(project_at(&member).language, Language::TypeScript);
        let root = workspace("ts-root", &["tsconfig.json"]);
        assert_eq!(project_at(&root).language, Language::TypeScript);
        let plain = workspace("js", &["packages/a/package.json", "node_modules/x/tsconfig.json", "other/a/tsconfig.json"]);
        assert_eq!(project_at(&plain).language, Language::JavaScript);
        let single = std::env::temp_dir().join(format!("ward-node-single-{}", std::process::id()));
        fs::create_dir_all(&single).unwrap();
        assert_eq!(project_at(&single).language, Language::JavaScript);
        for dir in [member, root, plain, single] {
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn workspace_patterns_decide_which_directories_are_listed_and_which_are_members() {
        let root = workspace("members", &["packages/web/package.json", "packages/native/package.json", "packages/native/Cargo.toml", "other/loose/package.json"]);
        assert!(lists_by_pattern(&root, &root.join("packages/web")));
        assert!(!lists_by_pattern(&root, &root.join("other/loose")));
        assert!(is_member(&root, &root.join("packages/web")));
        assert!(!is_member(&root, &root.join("packages/native")));
        assert!(!is_member(&root, &root.join("other/loose")));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn members_are_listed_sorted_apart_from_the_packages_another_language_builds() {
        let root = workspace("sorted", &["packages/b/package.json", "packages/a/tsconfig.json", "packages/native/package.json", "packages/native/pom.xml", "packages/empty/readme.md", "packages/node_modules/x/package.json"]);
        assert_eq!(workspace_members(&root), [root.join("packages/a"), root.join("packages/b")]);
        assert_eq!(own_language_member_directories(&root), [root.join("packages/native")]);
        fs::remove_dir_all(&root).unwrap();
        let single = std::env::temp_dir().join(format!("ward-node-no-workspace-{}", std::process::id()));
        fs::create_dir_all(single.join("packages/a")).unwrap();
        fs::write(single.join("packages/a").join(PACKAGE_JSON), "{}").unwrap();
        assert!(workspace_members(&single).is_empty() && own_language_member_directories(&single).is_empty());
        fs::remove_dir_all(single).unwrap();
    }
}
