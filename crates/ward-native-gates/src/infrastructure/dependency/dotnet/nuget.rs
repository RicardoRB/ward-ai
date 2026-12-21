//! `packages.lock.json` (versions 1 and 2) and `obj/project.assets.json` (version 3).

use crate::domain::dependency::{Ecosystem, PackageId};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

const DEPENDENCIES: &str = "dependencies";
/// The version of `project.assets.json` that Ward reads.
const ASSETS_FORMAT_VERSION: i64 = 3;

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: PackageId,
    pub direct: bool,
    pub requires: Vec<PackageId>,
}

fn root(text: &str) -> Result<Map<String, Value>, String> {
    let parsed: Value = serde_json::from_str(text).map_err(|_| "it is not valid JSON".to_owned())?;
    parsed.as_object().cloned().ok_or_else(|| "it is not a JSON object".to_owned())
}

fn map(value: Option<&Value>) -> Map<String, Value> {
    value.and_then(Value::as_object).cloned().unwrap_or_default()
}

fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or("")
}

fn version(root: &Map<String, Value>, supported: &[i64]) -> Result<(), String> {
    match root.get("version").and_then(Value::as_i64) {
        Some(number) if supported.contains(&number) => Ok(()),
        _ => Err(format!("unsupported version {}", root.get("version").map_or_else(|| "null".to_owned(), ToString::to_string))),
    }
}

fn id(name: &str, version: &str) -> PackageId {
    PackageId::new(Ecosystem::NuGet, name, version)
}

fn key(name: &str) -> String {
    name.to_lowercase()
}

fn required(dependencies: &Map<String, Value>, by_name: &HashMap<String, PackageId>) -> Vec<PackageId> {
    dependencies.keys().filter_map(|name| by_name.get(&key(name)).cloned()).collect()
}

pub fn lock(content: &str) -> Result<Vec<Entry>, String> {
    let root = root(content)?;
    version(&root, &[1, 2])?;
    let mut entries = Vec::new();
    for target in map(root.get(DEPENDENCIES)).values() {
        entries.extend(lock_target(&map(Some(target))));
    }
    Ok(entries)
}

fn lock_target(target: &Map<String, Value>) -> Vec<Entry> {
    let mut by_name = HashMap::new();
    for (name, value) in target {
        let body = map(Some(value));
        let resolved = text(body.get("resolved"));
        if !resolved.is_empty() {
            by_name.insert(key(name), id(name, resolved));
        }
    }
    let mut entries = Vec::new();
    for (name, value) in target {
        let body = map(Some(value));
        if let Some(id) = by_name.get(&key(name)) {
            entries.push(Entry { id: id.clone(), direct: text(body.get("type")) == "Direct", requires: required(&map(body.get(DEPENDENCIES)), &by_name) });
        }
    }
    entries
}

pub fn assets(content: &str) -> Result<Vec<Entry>, String> {
    let root = root(content)?;
    version(&root, &[ASSETS_FORMAT_VERSION])?;
    let groups = map(root.get("projectFileDependencyGroups"));
    let mut entries = Vec::new();
    for (framework, target) in &map(root.get("targets")) {
        entries.extend(assets_target(&map(Some(target)), &declared(groups.get(framework))));
    }
    Ok(entries)
}

fn assets_target(target: &Map<String, Value>, declared: &HashSet<String>) -> Vec<Entry> {
    let mut by_name = HashMap::new();
    for (library, value) in target {
        let Some(slash) = library.rfind('/').filter(|slash| *slash > 0) else { continue };
        if text(map(Some(value)).get("type")) == "package" {
            by_name.insert(key(&library[..slash]), id(&library[..slash], &library[slash + 1..]));
        }
    }
    by_name
        .values()
        .map(|id| {
            let body = map(target.get(&format!("{}/{}", id.name, id.version)));
            Entry { id: id.clone(), direct: declared.contains(&key(&id.name)), requires: required(&map(body.get(DEPENDENCIES)), &by_name) }
        })
        .collect()
}

/// The package names a target framework's `projectFileDependencyGroups` lists (`Name >= 1.0`).
fn declared(group: Option<&Value>) -> HashSet<String> {
    group
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|item| {
            let line = text(Some(item)).trim();
            key(line.split(' ').next().unwrap_or(line))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(entries: &[Entry]) -> Vec<String> {
        let mut lines: Vec<String> = entries.iter().map(|entry| format!("{} {} {} {}", entry.id.name, entry.id.version, entry.direct, entry.requires.iter().map(|id| id.name.clone()).collect::<Vec<_>>().join(","))).collect();
        lines.sort();
        lines
    }

    #[test]
    fn a_lock_file_has_one_entry_per_resolved_package_of_each_target() {
        let text = r#"{"version":2,"dependencies":{"net8.0":{"A":{"type":"Direct","resolved":"1.0.0","dependencies":{"b":"1.0","Gone":"1"}},"B":{"type":"Transitive","resolved":"2.0.0"},"Project":{"type":"Project"}}}}"#;
        assert_eq!(summary(&lock(text).unwrap()), ["A 1.0.0 true B", "B 2.0.0 false "]);
    }

    #[test]
    fn an_assets_file_marks_the_declared_packages_as_direct() {
        let text = r#"{"version":3,"targets":{"net8.0":{"A/1.0.0":{"type":"package","dependencies":{"B":"1.0"}},"B/2.0.0":{"type":"package"},"Lib/1.0.0":{"type":"project"},"/":{"type":"package"}}},"projectFileDependencyGroups":{"net8.0":["a >= 1.0.0"]}}"#;
        assert_eq!(summary(&assets(text).unwrap()), ["A 1.0.0 true B", "B 2.0.0 false "]);
        assert_eq!(declared(None).len(), 0);
        assert_eq!(declared(Some(&Value::Array(vec![Value::String("Solo".into())]))), HashSet::from(["solo".to_owned()]));
    }

    #[test]
    fn a_broken_file_names_the_problem() {
        assert_eq!(lock("{").unwrap_err(), "it is not valid JSON");
        assert_eq!(lock("[]").unwrap_err(), "it is not a JSON object");
        assert_eq!(lock("{}").unwrap_err(), "unsupported version null");
        assert_eq!(lock(r#"{"version":3}"#).unwrap_err(), "unsupported version 3");
        assert_eq!(assets(r#"{"version":2}"#).unwrap_err(), "unsupported version 2");
    }
}
