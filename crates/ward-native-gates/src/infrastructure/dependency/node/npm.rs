//! `package-lock.json` and `npm-shrinkwrap.json`, lockfile versions 1 to 3.

use super::lock::{npm_id, registry_tarball, Collector, NodeLock};
use crate::domain::dependency::PackageId;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};

const NODE_MODULES: &str = "node_modules/";
const SEGMENT: &str = "/node_modules/";
const OLDEST: i64 = 1;
const NEWEST: i64 = 3;

#[derive(Debug, Clone)]
struct NpmEntry {
    name: String,
    version: String,
    resolved: String,
    link: String,
    required: BTreeSet<String>,
}

fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or("").to_owned()
}

fn name_of(key: &str) -> String {
    key.rfind(NODE_MODULES).map_or_else(|| key.to_owned(), |cut| key[cut + NODE_MODULES.len()..].to_owned())
}

fn entry_of(key: &str, body: &Map<String, Value>) -> NpmEntry {
    let is_link = body.get("link") == Some(&Value::Bool(true));
    let declared = text(body.get("name"));
    let required = ["dependencies", "optionalDependencies", "peerDependencies"]
        .iter()
        .filter_map(|section| body.get(*section).and_then(Value::as_object))
        .flat_map(|dependencies| dependencies.keys().cloned())
        .collect();
    NpmEntry {
        name: if declared.is_empty() { name_of(key) } else { declared },
        version: text(body.get("version")),
        resolved: text(body.get("resolved")),
        link: if is_link { text(body.get("resolved")) } else { String::new() },
        required,
    }
}

/// Lockfile version 1 nests `dependencies`; flattens the tree into `node_modules/` keys.
fn flatten(entries: &mut Vec<(String, NpmEntry)>, parent: &str, tree: Option<&Value>) {
    let Some(dependencies) = tree.and_then(Value::as_object) else { return };
    for (name, value) in dependencies {
        let Some(body) = value.as_object() else { continue };
        let key = if parent.is_empty() { format!("{NODE_MODULES}{name}") } else { format!("{parent}{SEGMENT}{name}") };
        let required = body.get("requires").and_then(Value::as_object).map(|requires| requires.keys().cloned().collect()).unwrap_or_default();
        let entry = NpmEntry { name: name.clone(), version: text(body.get("version")), resolved: text(body.get("resolved")), link: String::new(), required };
        entries.push((key.clone(), entry));
        flatten(entries, &key, body.get("dependencies"));
    }
}

fn version(declared: Option<&Value>) -> Result<i64, String> {
    match declared.and_then(Value::as_i64) {
        Some(number) if (OLDEST..=NEWEST).contains(&number) => Ok(number),
        _ => Err(format!("unsupported lockfileVersion {}", declared.map_or_else(|| "null".to_owned(), |value| value.as_str().map_or_else(|| value.to_string(), str::to_owned)))),
    }
}

/// Reads the lockfile text; the error is the reason, without the file name.
pub fn read(content: &str) -> Result<NodeLock, String> {
    let parsed: Value = serde_json::from_str(content).map_err(|_| "it is not valid JSON".to_owned())?;
    let root = parsed.as_object().ok_or("it is not a JSON object")?;
    let mut entries: Vec<(String, NpmEntry)> = Vec::new();
    if version(root.get("lockfileVersion"))? == OLDEST {
        flatten(&mut entries, "", root.get("dependencies"));
    } else if let Some(packages) = root.get("packages").and_then(Value::as_object) {
        for (key, value) in packages {
            if let Some(body) = value.as_object() {
                entries.push((key.clone(), entry_of(key, body)));
            }
        }
    } else {
        return Err("it has no packages section".to_owned());
    }
    Ok(to_lock(entries.into_iter().collect()))
}

fn is_package(key: &str, entry: &NpmEntry) -> bool {
    key.contains(NODE_MODULES) && entry.link.is_empty() && !entry.version.is_empty()
}

fn id_of(entries: &HashMap<String, NpmEntry>, key: Option<String>) -> Option<PackageId> {
    let key = key?;
    let entry = entries.get(&key)?;
    is_package(&key, entry).then(|| npm_id(&entry.name, &entry.version))
}

/// The key of `name` as seen from `from`: its own `node_modules`, then each ancestor's.
fn lookup(entries: &HashMap<String, NpmEntry>, from: &str, name: &str) -> Option<String> {
    let mut base = from.to_owned();
    loop {
        let key = format!("{}{NODE_MODULES}{name}", if base.is_empty() { String::new() } else { format!("{base}/") });
        if entries.contains_key(&key) {
            return Some(key);
        }
        if base.is_empty() {
            return None;
        }
        base = base.rfind(SEGMENT).map_or_else(String::new, |cut| base[..cut].to_owned());
    }
}

fn to_lock(entries: HashMap<String, NpmEntry>) -> NodeLock {
    let mut collector = Collector::default();
    for (key, entry) in &entries {
        if is_package(key, entry) {
            let required: BTreeSet<PackageId> = entry.required.iter().filter_map(|name| id_of(&entries, lookup(&entries, key, name))).collect();
            collector.add(npm_id(&entry.name, &entry.version), entry.resolved.is_empty() || registry_tarball(&entry.resolved), required);
        }
    }
    NodeLock { packages: collector.packages(), directs: Box::new(move |member, name, _| id_of(&entries, lookup(&entries, member, name))) }
}
