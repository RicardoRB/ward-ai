//! Reads a Python project's package manager, target version and framework from its files.

use crate::domain::project::{BuildTool, Framework, Language, Project};
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::Path;
use toml::{Table, Value};

const DEFAULT_PYTHON_VERSION: &str = "3.14";
const MARKERS: [&str; 3] = ["pyproject.toml", "setup.py", "setup.cfg"];

/// Whether `dir` holds `pyproject.toml`, `setup.py` or `setup.cfg`.
pub fn has_build_file(dir: &Path) -> bool {
    MARKERS.iter().any(|marker| dir.join(marker).is_file())
}

/// Whether `candidate` is a uv workspace member of `root`: it has a `pyproject.toml`, is listed in
/// `tool.uv.workspace.members` of the root and not in `exclude`.
pub fn is_member(root: &Path, candidate: &Path) -> bool {
    if !candidate.join("pyproject.toml").is_file() {
        return false;
    }
    let table = pyproject(root);
    let globs = |key: &str| -> Vec<String> {
        path(&table, &["tool", "uv", "workspace", key]).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
    };
    super::globs::matches_any(&globs("members"), root, candidate) && !super::globs::matches_any(&globs("exclude"), root, candidate)
}

/// The source roots of the Python project at `root`, read from its `pyproject.toml` without running
/// a tool: a uv workspace gives the roots of its members, a project the `from` directories of its
/// Poetry `packages`, else its `src/` directory, else the project directory. A root is relative to
/// `root` and ends with `/`; the project directory itself is the empty string.
pub fn source_roots(root: &Path) -> Vec<String> {
    let table = pyproject(root);
    let mut roots = BTreeSet::new();
    if workspace_globs(&table, "members").is_empty() {
        roots.extend(roots_of(root, root, &table));
    } else {
        for member in workspace_members(root) {
            roots.extend(roots_of(root, &member, &pyproject(&member)));
        }
    }
    log::debug!("event=python-layout roots={}", roots.len());
    roots.into_iter().collect()
}

fn workspace_globs(table: &Table, key: &str) -> Vec<String> {
    path(table, &["tool", "uv", "workspace", key]).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}

/// The directories below `root` that uv accepts as workspace members, sorted.
///
/// shortcut: the search stops at `MEMBER_DEPTH` levels, as the 0.12.x search does; upgrade when a
/// workspace nests members deeper.
fn workspace_members(root: &Path) -> Vec<std::path::PathBuf> {
    let mut found = BTreeSet::new();
    collect_members(root, root, 0, &mut found);
    found.into_iter().collect()
}

const MEMBER_DEPTH: usize = 8;

fn collect_members(root: &Path, dir: &Path, depth: usize, found: &mut BTreeSet<std::path::PathBuf>) {
    if depth >= MEMBER_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()) {
        let hidden = path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        if is_member(root, &path) {
            found.insert(path.clone());
        }
        collect_members(root, &path, depth + 1, found);
    }
}

/// The roots one project directory contributes.
fn roots_of(root: &Path, dir: &Path, table: &Table) -> Vec<String> {
    let packages: Vec<String> = path(table, &["tool", "poetry", "packages"])
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .map(|package| package.get("from").and_then(Value::as_str).unwrap_or_default().to_owned())
        .collect();
    if !packages.is_empty() {
        return packages.iter().map(|from| relative_root(root, &dir.join(from))).collect();
    }
    let src = dir.join("src");
    vec![relative_root(root, if holds_python(&src, 0) { &src } else { dir })]
}

/// Whether `dir` holds a Python file: a `src/` of Java or Kotlin sources is not a Python source root.
fn holds_python(dir: &Path, depth: usize) -> bool {
    if depth >= MEMBER_DEPTH {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().map(|entry| entry.path()).any(|path| if path.is_dir() { holds_python(&path, depth + 1) } else { path.extension().is_some_and(|extension| extension == "py") })
}

fn relative_root(root: &Path, dir: &Path) -> String {
    let relative = dir.strip_prefix(root).unwrap_or(dir);
    let parts: Vec<String> = relative.components().filter_map(|part| match part {
        std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
        _ => None,
    }).collect();
    if parts.is_empty() { String::new() } else { format!("{}/", parts.join("/")) }
}

/// Whether `dir` holds a Python marker: a build file or a requirements file.
pub fn has_marker(dir: &Path) -> bool {
    has_build_file(dir) || !requirement_files(dir).is_empty()
}

/// The Python project at `dir`, when it holds a Python build file or a requirements file. A `.venv`
/// of a pip project is its wrapper, the executable that pip projects run through.
pub fn project_at(dir: &Path) -> Option<Project> {
    if !has_marker(dir) {
        return None;
    }
    let pyproject = pyproject(dir);
    let build_tool = manager(dir, &pyproject);
    Some(Project {
        build_tool,
        framework: framework(dir, &pyproject),
        language_version: version(dir, &pyproject),
        wrapper: build_tool == BuildTool::Pip && dir.join(".venv").is_dir(),
        ..Project::new(dir.to_path_buf(), Language::Python, build_tool, Framework::None)
    })
}

/// A missing, unreadable or malformed file is an empty table.
fn pyproject(dir: &Path) -> Table {
    fs::read_to_string(dir.join("pyproject.toml")).ok().and_then(|text| text.parse().ok()).unwrap_or_default()
}

fn path<'a>(table: &'a Table, keys: &[&str]) -> Option<&'a Value> {
    let (first, rest) = keys.split_first()?;
    rest.iter().try_fold(table.get(*first)?, |value, key| value.get(*key))
}

/// The first rule that matches decides the manager: uv, Poetry, PDM, Hatch, else pip.
fn manager(dir: &Path, pyproject: &Table) -> BuildTool {
    let has = |file: &str| dir.join(file).is_file();
    let table = |keys: &[&str]| path(pyproject, keys).is_some_and(Value::is_table);
    // `uv init` and `poetry new` write no lock and no table: only the build backend names the tool
    let backend = path(pyproject, &["build-system", "build-backend"]).and_then(Value::as_str).unwrap_or_default();
    if has("uv.lock") || table(&["tool", "uv"]) {
        BuildTool::Uv
    } else if has("poetry.lock") || table(&["tool", "poetry"]) {
        BuildTool::Poetry
    } else if has("pdm.lock") {
        BuildTool::Pdm
    } else if table(&["tool", "hatch"]) {
        BuildTool::Hatch
    } else if backend == "uv_build" {
        BuildTool::Uv
    } else if backend.starts_with("poetry.") {
        BuildTool::Poetry
    } else {
        BuildTool::Pip
    }
}

/// The target version: .python-version, then requires-python, then the default.
fn version(dir: &Path, pyproject: &Table) -> String {
    let from_file = fs::read_to_string(dir.join(".python-version"))
        .ok()
        .and_then(|text| text.lines().next().and_then(major_minor));
    let from_requires = path(pyproject, &["project", "requires-python"]).and_then(Value::as_str).and_then(major_minor);
    from_file.or(from_requires).unwrap_or_else(|| DEFAULT_PYTHON_VERSION.to_owned())
}

// shortcut: the first major.minor in requires-python is the lower bound, as in the Java build; an
// exclusive bound such as >3.10 reads as 3.10, upgrade with a real range parser.
fn major_minor(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    (0..bytes.len()).filter(|&at| at == 0 || !bytes[at - 1].is_ascii_digit()).find_map(|at| {
        let major = digits(&bytes[at..]);
        let after = at + major;
        let dot = major > 0 && bytes.get(after) == Some(&b'.');
        let minor = if dot { digits(&bytes[after + 1..]) } else { 0 };
        (minor > 0).then(|| text[at..after + 1 + minor].to_owned())
    })
}

fn digits(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|byte| byte.is_ascii_digit()).count()
}

/// Django (declared or a manage.py), then FastAPI, then Flask.
fn framework(dir: &Path, pyproject: &Table) -> Framework {
    let declared = declared(dir, pyproject);
    if declared.contains("django") || dir.join("manage.py").is_file() {
        Framework::Django
    } else if declared.contains("fastapi") {
        Framework::FastApi
    } else if declared.contains("flask") {
        Framework::Flask
    } else {
        Framework::None
    }
}

/// The normalised names the project declares in pyproject.toml and its requirements files.
fn declared(dir: &Path, pyproject: &Table) -> HashSet<String> {
    let mut names = HashSet::new();
    add_requirements(&mut names, path(pyproject, &["project", "dependencies"]));
    add_groups(&mut names, path(pyproject, &["project", "optional-dependencies"]));
    add_groups(&mut names, path(pyproject, &["dependency-groups"]));
    add_poetry(&mut names, path(pyproject, &["tool", "poetry", "dependencies"]));
    if let Some(Value::Table(groups)) = path(pyproject, &["tool", "poetry", "group"]) {
        groups.values().for_each(|group| add_poetry(&mut names, group.get("dependencies")));
    }
    for file in requirement_files(dir) {
        let text = fs::read_to_string(file).unwrap_or_default();
        names.extend(text.lines().filter_map(name_of));
    }
    names
}

fn requirement_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|file| {
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            name.starts_with("requirements") && name.ends_with(".txt")
        })
        .collect()
}

fn add_requirements(names: &mut HashSet<String>, value: Option<&Value>) {
    if let Some(Value::Array(items)) = value {
        names.extend(items.iter().filter_map(Value::as_str).filter_map(name_of));
    }
}

fn add_groups(names: &mut HashSet<String>, value: Option<&Value>) {
    if let Some(Value::Table(groups)) = value {
        groups.values().for_each(|group| add_requirements(names, Some(group)));
    }
}

fn add_poetry(names: &mut HashSet<String>, value: Option<&Value>) {
    if let Some(Value::Table(dependencies)) = value {
        names.extend(dependencies.keys().filter(|name| *name != "python").map(|name| normalise(name)));
    }
}

/// The normalised name of a PEP 508 requirement, when it has one.
fn name_of(requirement: &str) -> Option<String> {
    let text = requirement.trim_start();
    let first = text.chars().next().filter(char::is_ascii_alphanumeric)?;
    let len = text.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')).count();
    let _ = first;
    Some(normalise(&text[..len]))
}

/// The name as PEP 503 normalises it.
fn normalise(name: &str) -> String {
    let mut result = String::new();
    for c in name.to_lowercase().chars() {
        let separator = matches!(c, '-' | '_' | '.');
        if separator && result.ends_with('-') {
            continue;
        }
        result.push(if separator { '-' } else { c });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-cli-py-{label}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn detect(label: &str, files: &[(&str, &str)]) -> Project {
        let dir = temp(label);
        for (name, text) in files {
            fs::write(dir.join(name), text).unwrap();
        }
        let project = project_at(&dir).expect("python project");
        fs::remove_dir_all(dir).unwrap();
        project
    }

    #[test]
    fn a_directory_without_a_python_build_file_is_not_a_python_project() {
        assert!(project_at(&temp("none")).is_none());
    }

    #[test]
    fn the_manager_is_decided_by_the_first_matching_rule() {
        let manager = |label: &str, files: &[(&str, &str)]| detect(label, files).build_tool;
        assert_eq!(manager("m1", &[("setup.py", ""), ("uv.lock", "")]), BuildTool::Uv);
        assert_eq!(manager("m9", &[("pyproject.toml", "[build-system]\nbuild-backend = \"uv_build\"\n")]), BuildTool::Uv);
        assert_eq!(manager("m10", &[("pyproject.toml", "[build-system]\nbuild-backend = \"poetry.core.masonry.api\"\n")]), BuildTool::Poetry);
        assert_eq!(manager("m2", &[("pyproject.toml", "[tool.uv]\n")]), BuildTool::Uv);
        assert_eq!(manager("m3", &[("pyproject.toml", ""), ("poetry.lock", "")]), BuildTool::Poetry);
        assert_eq!(manager("m4", &[("pyproject.toml", "[tool.poetry]\nname = \"x\"\n")]), BuildTool::Poetry);
        assert_eq!(manager("m5", &[("setup.cfg", ""), ("pdm.lock", "")]), BuildTool::Pdm);
        assert_eq!(manager("m6", &[("pyproject.toml", "[tool.hatch]\n")]), BuildTool::Hatch);
        assert_eq!(manager("m7", &[("setup.py", "")]), BuildTool::Pip);
        assert_eq!(manager("m8", &[("pyproject.toml", "not toml [")]), BuildTool::Pip);
    }

    #[test]
    fn the_version_comes_from_the_version_file_then_requires_python_then_the_default() {
        let version = |label: &str, files: &[(&str, &str)]| detect(label, files).language_version;
        assert_eq!(version("v1", &[("setup.py", ""), (".python-version", "3.11.4\n")]), "3.11");
        assert_eq!(version("v2", &[("pyproject.toml", "[project]\nrequires-python = \">=3.12,<4\"\n")]), "3.12");
        assert_eq!(version("v3", &[("setup.py", ""), (".python-version", "pypy\n")]), "3.14");
        assert_eq!(version("v4", &[("setup.py", "")]), "3.14");
    }

    #[test]
    fn major_minor_reads_the_first_pair_of_numbers() {
        assert_eq!(major_minor(">=3.12"), Some("3.12".to_owned()));
        assert_eq!(major_minor("cpython-3.9.1"), Some("3.9".to_owned()));
        assert_eq!(major_minor("3"), None);
        assert_eq!(major_minor("3."), None);
        assert_eq!(major_minor(""), None);
    }

    #[test]
    fn the_framework_is_read_from_the_declared_packages_and_manage_py() {
        let framework = |label: &str, files: &[(&str, &str)]| detect(label, files).framework;
        let deps = |names: &str| format!("[project]\ndependencies = [{names}]\n");
        assert_eq!(framework("f1", &[("pyproject.toml", &deps("\"Django>=4\""))]), Framework::Django);
        assert_eq!(framework("f2", &[("setup.py", ""), ("manage.py", "")]), Framework::Django);
        assert_eq!(framework("f3", &[("pyproject.toml", &deps("\"fastapi[all]>=0.1\""))]), Framework::FastApi);
        assert_eq!(framework("f4", &[("pyproject.toml", &deps("\"Flask_X\", \"flask\""))]), Framework::Flask);
        assert_eq!(framework("f5", &[("pyproject.toml", &deps("\"requests\""))]), Framework::None);
        assert_eq!(framework("f6", &[("pyproject.toml", "[project.optional-dependencies]\nweb = [\"flask\"]\n")]), Framework::Flask);
        assert_eq!(framework("f7", &[("pyproject.toml", "[dependency-groups]\ndev = [\"fastapi\", {include-group = \"x\"}]\n")]), Framework::FastApi);
        assert_eq!(framework("f8", &[("pyproject.toml", "[tool.poetry.dependencies]\npython = \"^3.12\"\nDjango = \"*\"\n")]), Framework::Django);
        assert_eq!(framework("f9", &[("pyproject.toml", "[tool.poetry.group.dev.dependencies]\nflask = \"*\"\n")]), Framework::Flask);
        assert_eq!(framework("f10", &[("setup.py", ""), ("requirements-dev.txt", "# c\nFastAPI==1\n")]), Framework::FastApi);
    }

    #[test]
    fn names_are_normalised_like_pep_503() {
        assert_eq!(name_of("  Foo__Bar.baz>=1"), Some("foo-bar-baz".to_owned()));
        assert_eq!(name_of("-r other.txt"), None);
        assert_eq!(name_of(""), None);
    }

    fn roots(label: &str, files: &[(&str, &str)]) -> Vec<String> {
        let dir = temp(label);
        for (name, text) in files {
            let file = dir.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        let found = source_roots(&dir);
        fs::remove_dir_all(dir).unwrap();
        found
    }

    #[test]
    fn the_source_roots_are_poetry_packages_then_src_then_the_project_directory() {
        assert_eq!(roots("roots-plain", &[("pyproject.toml", "")]), [""]);
        assert_eq!(roots("roots-src", &[("pyproject.toml", ""), ("src/app/__init__.py", "")]), ["src/"]);
        // A src/ of Java sources is not a Python root: the modules at the project directory resolve.
        assert_eq!(roots("roots-java-src", &[("pyproject.toml", ""), ("src/app/A.java", "")]), [""]);
        let poetry = "[tool.poetry]\npackages = [{ include = \"app\", from = \"lib\" }, { include = \"b\" }]\n";
        assert_eq!(roots("roots-poetry", &[("pyproject.toml", poetry)]), ["", "lib/"]);
    }

    #[test]
    fn a_uv_workspace_contributes_the_roots_of_its_members() {
        let root = "[tool.uv.workspace]\nmembers = [\"libs/*\"]\nexclude = [\"libs/old\"]\n";
        let found = roots(
            "roots-uv",
            &[("pyproject.toml", root), ("libs/a/pyproject.toml", ""), ("libs/a/src/a/__init__.py", ""), ("libs/b/pyproject.toml", ""), ("libs/old/pyproject.toml", "")],
        );
        assert_eq!(found, ["libs/a/src/", "libs/b/"]);
    }
}
