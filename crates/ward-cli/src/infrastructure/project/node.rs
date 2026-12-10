//! A TypeScript or JavaScript project's manager, framework, workspace and Node version, from files.
//! shortcut: the first number of an `engines.node` range is the version, not a semver range parse,
//! as in 0.12.x; upgrade if a real range gives a wrong lower bound. `pnpm-workspace.yaml` is read by
//! line, not as YAML.

use super::globs;
use super::walk::MAX_SEARCH_DEPTH;
use crate::domain::project::{BuildTool, Framework, Language, Project, TaskRunner};
use serde_json::Value;
use std::fs;
use std::path::Path;

pub const PACKAGE_JSON: &str = "package.json";
pub const TSCONFIG: &str = "tsconfig.json";
const TURBO_JSON: &str = "turbo.json";
const PNPM_WORKSPACE: &str = "pnpm-workspace.yaml";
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
    let language = if dir.join(TSCONFIG).is_file() || has_typescript_member(dir, &manifest) { Language::TypeScript } else { Language::JavaScript };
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

/// The workspace patterns of `root`: the `workspaces` field and `pnpm-workspace.yaml`, without the
/// negations.
fn patterns(root: &Path, manifest: &Value) -> Vec<String> {
    let workspaces = manifest.get("workspaces");
    let listed = workspaces.and_then(|value| value.get("packages")).or(workspaces);
    let mut patterns: Vec<String> = listed.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    patterns.extend(pnpm_patterns(root));
    patterns.retain(|pattern| !pattern.starts_with('!'));
    patterns
}

fn pnpm_patterns(root: &Path) -> Vec<String> {
    let Ok(text) = fs::read_to_string(root.join(PNPM_WORKSPACE)) else {
        return Vec::new();
    };
    let mut in_packages = false;
    let mut patterns = Vec::new();
    for line in text.lines() {
        let top_level = !line.starts_with(char::is_whitespace) && !line.is_empty() && line.contains(':');
        if top_level {
            in_packages = line.starts_with("packages:");
        } else if let Some(item) = in_packages.then(|| line.trim_start().strip_prefix('-')).flatten() {
            patterns.push(item.trim().trim_matches(|c| c == '\'' || c == '"').to_owned());
        }
    }
    patterns
}

/// Whether the workspace patterns of `root` match `candidate`.
pub fn lists_by_pattern(root: &Path, candidate: &Path) -> bool {
    globs::matches_any(&patterns(root, &manifest(root)), root, candidate)
}

/// The members of `root`'s workspace that hold another language's build file, sorted: each is that
/// language's project, which init configures on its own.
pub fn own_language_member_directories(root: &Path) -> Vec<std::path::PathBuf> {
    let patterns = patterns(root, &manifest(root));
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
fn has_typescript_member(root: &Path, manifest: &Value) -> bool {
    let patterns = patterns(root, manifest);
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
    let patterns = patterns(root, &manifest(root));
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
