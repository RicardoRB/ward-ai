//! Reads `package.json`: the dependency sections with the line of each name, the lockfile flag
//! and the package manager version.

use super::paths;
use crate::domain::build_policy::{BuildEcosystem, BuildFileError, BuildModel, BuildModelReader, Declaration, DeclarationKind, Flag, ToolVersion};
use regex::Regex;
use serde_json::{Map, Value};
use std::path::Path;

const FILE: &str = "package.json";
const SECTIONS: [&str; 4] = ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"];
const LOCKFILES: [&str; 4] = ["package-lock.json", "pnpm-lock.yaml", "yarn.lock", "bun.lock"];

pub struct NodeBuildReader;

fn json(root: &Path, dir: &str) -> Result<Map<String, Value>, BuildFileError> {
    let file = paths::file(root, dir, FILE);
    if !file.is_file() {
        return Ok(Map::new());
    }
    let shown = paths::relative(dir, FILE);
    log::debug!("event=build-policy-read-node file={shown}");
    match serde_json::from_str::<Value>(&paths::read(&file, &shown)?) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(BuildFileError::new(&shown, "the file is not a JSON object")),
        Err(_) => Err(BuildFileError::new(&shown, "the file is not valid JSON")),
    }
}

fn text(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

impl BuildModelReader for NodeBuildReader {
    fn modules(&self, root: &Path, dir: &str) -> Result<Vec<String>, BuildFileError> {
        let manifest = json(root, dir)?;
        let workspaces = match manifest.get("workspaces") {
            Some(Value::Object(map)) => map.get("packages"),
            other => other,
        };
        let patterns: Vec<String> = workspaces.and_then(Value::as_array).map(|list| list.iter().filter_map(|item| item.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        Ok(paths::workspace_members(root, dir, &patterns, FILE))
    }

    fn read(&self, root: &Path, dir: &str) -> Result<BuildModel, BuildFileError> {
        let manifest = json(root, dir)?;
        if manifest.is_empty() {
            return Ok(BuildModel::default());
        }
        let shown = paths::relative(dir, FILE);
        let source = paths::read(&paths::file(root, dir, FILE), &shown)?;
        let locked = LOCKFILES.iter().any(|name| paths::file(root, dir, name).is_file());
        let mut declarations = Vec::new();
        for section in SECTIONS {
            let Some(Value::Object(entries)) = manifest.get(section) else { continue };
            let start = source.find(&format!("\"{section}\"")).unwrap_or(0);
            for (name, version) in entries {
                let line = source[start..].find(&format!("\"{name}\"")).map_or(0, |offset| paths::line_at(&source, start + offset));
                declarations.push(Declaration {
                    ecosystem: BuildEcosystem::Node,
                    kind: DeclarationKind::Dependency,
                    name: name.clone(),
                    version: Some(text(version)),
                    section: section.to_owned(),
                    identity: String::new(),
                    file: shown.clone(),
                    line,
                    flag: if locked { Flag::Locked } else { Flag::None },
                });
            }
        }
        Ok(BuildModel { declarations, tools: package_manager(&manifest, &source, &shown), ..BuildModel::default() })
    }
}

fn package_manager(manifest: &Map<String, Value>, source: &str, shown: &str) -> Vec<ToolVersion> {
    let Some(manager) = manifest.get("packageManager").and_then(Value::as_str) else { return Vec::new() };
    let Ok(pattern) = Regex::new(r"^(npm|pnpm|yarn|bun)@(\d+(?:\.\d+)*)") else { return Vec::new() };
    pattern
        .captures(manager)
        .map(|found| ToolVersion { tool: found[1].to_owned(), version: found[2].to_owned(), file: shown.to_owned(), line: paths::line_of(source, "\"packageManager\"") })
        .into_iter()
        .collect()
}
