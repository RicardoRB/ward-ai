//! The packages a `pyproject.toml` declares and the scope each one has.

use super::names::{name_of, normalize};
use crate::domain::dependency::{DependencyScope, InventoryError};
use std::path::Path;
use toml::{Table, Value};

pub const PYPROJECT: &str = "pyproject.toml";

#[derive(Debug, Clone)]
pub struct PythonManifest {
    /// The member directory relative to the project root, `""` for the root.
    pub path: String,
    /// The `pyproject.toml` of the member relative to the project root.
    pub manifest: String,
    /// The normalized `project.name`, the key of the member in the lockfile.
    pub lock_key: String,
    /// In declaration order, one entry per name.
    pub declared: Vec<(String, DependencyScope)>,
}

impl PythonManifest {
    pub fn declares_packages(&self) -> bool {
        !self.declared.is_empty()
    }

    /// The member at `dir`; a directory without `pyproject.toml` declares nothing.
    pub fn read(root: &Path, dir: &Path) -> Result<PythonManifest, InventoryError> {
        let path = relative(root, dir);
        let manifest = join(&path, PYPROJECT);
        let file = dir.join(PYPROJECT);
        if !file.is_file() {
            return Ok(PythonManifest { path, manifest, lock_key: String::new(), declared: Vec::new() });
        }
        let project = root.to_string_lossy();
        let text = std::fs::read_to_string(&file).map_err(|_| InventoryError::new(&project, &manifest, "it cannot be read", "check its permissions"))?;
        let parsed: Table = text.parse().map_err(|error: toml::de::Error| InventoryError::new(&project, &manifest, &format!("{PYPROJECT} is not valid TOML: {}", error.message()), "fix the TOML syntax"))?;
        let mut declared = Vec::new();
        collect(&parsed, &mut declared);
        let lock_key = at(&parsed, &["project", "name"]).and_then(Value::as_str).map(normalize).unwrap_or_default();
        Ok(PythonManifest { path, manifest, lock_key, declared })
    }
}

pub fn relative(base: &Path, file: &Path) -> String {
    file.strip_prefix(base).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default()
}

pub fn join(first: &str, second: &str) -> String {
    match (first.is_empty(), second.is_empty()) {
        (true, _) => second.to_owned(),
        (_, true) => first.to_owned(),
        _ => format!("{first}/{second}"),
    }
}

fn at<'a>(table: &'a Table, path: &[&str]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    rest.iter().try_fold(table.get(*first)?, |value, key| value.as_table()?.get(*key))
}

fn collect(parsed: &Table, declared: &mut Vec<(String, DependencyScope)>) {
    requirements(declared, at(parsed, &["project", "dependencies"]), DependencyScope::Runtime);
    groups(declared, at(parsed, &["project", "optional-dependencies"]), false);
    groups(declared, at(parsed, &["dependency-groups"]), true);
    requirements(declared, at(parsed, &["tool", "uv", "dev-dependencies"]), DependencyScope::Development);
    poetry(declared, at(parsed, &["tool", "poetry", "dependencies"]), DependencyScope::Runtime);
    poetry(declared, at(parsed, &["tool", "poetry", "dev-dependencies"]), DependencyScope::Development);
    if let Some(Value::Table(groups)) = at(parsed, &["tool", "poetry", "group"]) {
        for (group, body) in groups {
            poetry(declared, body.as_table().and_then(|table| table.get("dependencies")), group_scope(group));
        }
    }
}

fn group_scope(group: &str) -> DependencyScope {
    if matches!(group, "test" | "tests") { DependencyScope::Test } else { DependencyScope::Development }
}

fn merge(declared: &mut Vec<(String, DependencyScope)>, name: String, scope: DependencyScope) {
    match declared.iter_mut().find(|(own, _)| *own == name) {
        Some((_, own)) => *own = DependencyScope::widest(*own, scope),
        None => declared.push((name, scope)),
    }
}

fn groups(declared: &mut Vec<(String, DependencyScope)>, table: Option<&Value>, dependency_groups: bool) {
    let Some(Value::Table(table)) = table else { return };
    for (key, items) in table {
        let scope = if dependency_groups { group_scope(key) } else { DependencyScope::Runtime };
        requirements(declared, Some(items), scope);
    }
}

fn requirements(declared: &mut Vec<(String, DependencyScope)>, items: Option<&Value>, scope: DependencyScope) {
    let Some(Value::Array(items)) = items else { return };
    for item in items {
        if let Some(name) = item.as_str().and_then(name_of) {
            merge(declared, name, scope);
        }
    }
}

fn poetry(declared: &mut Vec<(String, DependencyScope)>, table: Option<&Value>, scope: DependencyScope) {
    let Some(Value::Table(table)) = table else { return };
    for name in table.keys().filter(|name| *name != "python") {
        merge(declared, normalize(name), scope);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declared(text: &str) -> Vec<(String, DependencyScope)> {
        let parsed: Table = text.parse().unwrap();
        let mut declared = Vec::new();
        collect(&parsed, &mut declared);
        declared
    }

    #[test]
    fn every_section_has_its_scope_and_the_widest_wins() {
        let found = declared(
            r#"
[project]
name = "x"
dependencies = ["a>=1", "B_c"]
[project.optional-dependencies]
extra = ["d"]
[dependency-groups]
test = ["e", "a"]
lint = ["f", { include-group = "test" }]
[tool.uv]
dev-dependencies = ["g"]
[tool.poetry.dependencies]
python = "^3.11"
h = "1"
[tool.poetry.dev-dependencies]
i = "1"
[tool.poetry.group.tests.dependencies]
j = "1"
[tool.poetry.group.docs.dependencies]
k = "1"
"#,
        );
        let scopes: Vec<String> = found.iter().map(|(name, scope)| format!("{name}:{}", scope.name())).collect();
        assert_eq!(
            scopes,
            ["a:runtime", "b-c:runtime", "d:runtime", "e:test", "f:development", "g:development", "h:runtime", "i:development", "j:test", "k:development"]
        );
    }

    #[test]
    fn paths_join_and_relate_to_the_root() {
        assert_eq!(join("", "a"), "a");
        assert_eq!(join("a", ""), "a");
        assert_eq!(join("a", "b"), "a/b");
        assert_eq!(relative(Path::new("/r"), Path::new("/r/p/q")), "p/q");
        assert_eq!(relative(Path::new("/r"), Path::new("/r")), "");
    }
}
