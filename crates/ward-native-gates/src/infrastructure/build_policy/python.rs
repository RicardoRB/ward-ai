//! Reads `pyproject.toml`: project, optional and group dependencies, build requirements, Poetry
//! dependencies and the required uv version, each with its line.

use super::paths;
use super::tomltree::{self, field, keys, lookup};
use crate::domain::build_policy::{BuildEcosystem, BuildFileError, BuildModel, BuildModelReader, Declaration, DeclarationKind, Flag, ToolVersion};
use regex::Regex;
use std::path::Path;
use toml::de::{DeTable, DeValue};
use toml::Spanned;

const FILE: &str = "pyproject.toml";
const LOCKFILES: [&str; 2] = ["uv.lock", "poetry.lock"];

pub struct PythonBuildReader;

fn parse(root: &Path, dir: &str) -> Result<Option<(String, String)>, BuildFileError> {
    tomltree::parse_file(root, dir, FILE, "python")
}

struct Context<'a> {
    file: &'a str,
    text: &'a str,
    locked: bool,
    declarations: Vec<Declaration>,
}

impl Context<'_> {
    fn add(&mut self, kind: DeclarationKind, name: &str, version: &str, section: &str, offset: usize) {
        self.declarations.push(Declaration {
            ecosystem: BuildEcosystem::Python,
            kind,
            name: name.to_owned(),
            version: Some(version.to_owned()),
            section: section.to_owned(),
            identity: String::new(),
            file: self.file.to_owned(),
            line: paths::line_at(self.text, offset),
            flag: if self.locked { Flag::Locked } else { Flag::None },
        });
    }

    fn array(&mut self, root: &DeTable<'_>, path: &[&str], section: &str, kind: DeclarationKind) {
        let Some(DeValue::Array(items)) = lookup(root, path).map(Spanned::get_ref) else { return };
        for item in items.iter() {
            if let DeValue::String(requirement) = item.get_ref() {
                self.requirement(requirement, item.span().start, section, kind);
            }
        }
    }

    fn requirement(&mut self, text: &str, offset: usize, section: &str, kind: DeclarationKind) {
        let Ok(pattern) = Regex::new(r"^\s*([A-Za-z0-9][A-Za-z0-9._-]*)\s*(?:\[[^\]]*\])?\s*([^;@]*)(;.*)?$") else { return };
        let Some(found) = pattern.captures(text).filter(|_| !text.contains(" @ ")) else { return };
        let specifier = found[2].trim();
        self.add(kind, &found[1], if specifier.is_empty() { "*" } else { specifier }, section, offset);
    }

    fn table(&mut self, root: &DeTable<'_>, path: &[&str], section: &str) {
        let Some(DeValue::Table(table)) = lookup(root, path).map(Spanned::get_ref) else { return };
        for key in keys(table) {
            let mut inner = path.to_vec();
            inner.push(key);
            self.array(root, &inner, &format!("{section}.{}", quote(key)), DeclarationKind::Dependency);
        }
    }

    fn poetry(&mut self, root: &DeTable<'_>, path: &[&str], section: &str) {
        let Some(DeValue::Table(table)) = lookup(root, path).map(Spanned::get_ref) else { return };
        let python = Regex::new(r"^\d+(\.\d+)*$").ok();
        for (name, value) in table.iter() {
            let name = name.get_ref().as_ref();
            let version = match value.get_ref() {
                DeValue::String(text) => Some(text.as_ref().to_owned()),
                DeValue::Table(details) => match field(details, "version").map(Spanned::get_ref) {
                    Some(DeValue::String(text)) => Some(text.as_ref().to_owned()),
                    _ => None,
                },
                _ => None,
            };
            if let (false, Some(version)) = (name == "python", version) {
                let plain = python.as_ref().is_some_and(|pattern| pattern.is_match(&version));
                let spec = if plain { format!("=={version}") } else { version };
                self.add(DeclarationKind::Dependency, name, &spec, section, value.span().start);
            }
        }
    }
}

fn quote(key: &str) -> String {
    if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { key.to_owned() } else { format!("\"{key}\"") }
}

fn tools(root: &DeTable<'_>, text: &str, file: &str) -> Vec<ToolVersion> {
    let Some(required) = lookup(root, &["tool", "uv", "required-version"]) else { return Vec::new() };
    let DeValue::String(value) = required.get_ref() else { return Vec::new() };
    let Some(version) = Regex::new(r"\d+(\.\d+)*").ok().and_then(|pattern| pattern.find(value).map(|found| found.as_str().to_owned())) else { return Vec::new() };
    vec![ToolVersion { tool: "uv".to_owned(), version, file: file.to_owned(), line: paths::line_at(text, required.span().start) }]
}

impl BuildModelReader for PythonBuildReader {
    fn modules(&self, root: &Path, dir: &str) -> Result<Vec<String>, BuildFileError> {
        tomltree::workspace_members(root, dir, FILE, "python", &["tool", "uv", "workspace", "members"])
    }

    fn read(&self, root: &Path, dir: &str) -> Result<BuildModel, BuildFileError> {
        let Some((shown, text)) = parse(root, dir)? else { return Ok(BuildModel::default()) };
        let Ok(document) = DeTable::parse(&text) else { return Ok(BuildModel::default()) };
        let toml = document.get_ref();
        let locked = LOCKFILES.iter().any(|name| paths::file(root, dir, name).is_file());
        let mut context = Context { file: &shown, text: &text, locked, declarations: Vec::new() };
        context.array(toml, &["project", "dependencies"], "project.dependencies", DeclarationKind::Dependency);
        context.table(toml, &["project", "optional-dependencies"], "project.optional-dependencies");
        context.table(toml, &["dependency-groups"], "dependency-groups");
        context.array(toml, &["build-system", "requires"], "build-system.requires", DeclarationKind::BuildRequirement);
        context.poetry(toml, &["tool", "poetry", "dependencies"], "tool.poetry.dependencies");
        if let Some(DeValue::Table(groups)) = lookup(toml, &["tool", "poetry", "group"]).map(Spanned::get_ref) {
            for group in keys(groups) {
                context.poetry(toml, &["tool", "poetry", "group", group, "dependencies"], &format!("tool.poetry.group.{group}.dependencies"));
            }
        }
        let declarations = context.declarations;
        Ok(BuildModel { declarations, tools: tools(toml, &text, &shown), ..BuildModel::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_modules_are_the_uv_workspace_members_that_hold_a_project_file() {
        let root = std::env::temp_dir().join(format!("ward-python-modules-{}", std::process::id()));
        for member in ["packages/a", "packages/b", "packages/no-project", "apps/single"] {
            fs::create_dir_all(root.join(member)).expect("member folder");
        }
        for member in ["packages/a", "packages/b", "apps/single"] {
            fs::write(root.join(member).join(FILE), "[project]\nname = \"m\"\n").expect("member project");
        }
        fs::write(root.join(FILE), "[tool.uv.workspace]\nmembers = [\"packages/*\", \"apps/single\", \"absent\"]\n").expect("root project");
        assert_eq!(PythonBuildReader.modules(&root, "").expect("modules"), ["packages/a", "packages/b", "apps/single"]);
        assert!(PythonBuildReader.modules(&root, "packages/a").expect("a member without a workspace").is_empty());
        fs::remove_dir_all(root).expect("the project folder is removed");
    }
}
