//! `pnpm-lock.yaml`, lockfile versions 6.0 and 9.0.

use super::lock::{npm_id, Collector, NodeLock};
use super::yaml::{map, parse, text};
use crate::domain::dependency::PackageId;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

const EDGES: [&str; 2] = ["dependencies", "optionalDependencies"];
const IMPORTER_SECTIONS: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];
const VERSIONS: [&str; 2] = ["6.0", "9.0"];

pub fn read(content: &str) -> Result<NodeLock, String> {
    let root = parse(content)?;
    let version = text(root.get("lockfileVersion")).to_owned();
    if !VERSIONS.contains(&version.as_str()) {
        return Err(format!("unsupported lockfileVersion {version}"));
    }
    let packages = map(root.get("packages"));
    let split = version.starts_with('9');
    let graph = if split { map(root.get("snapshots")) } else { packages.clone() };
    let mut collector = Collector::default();
    for (key, body) in &graph {
        let id = parse_key(key)?;
        let meta = if split { map(packages.get(&base_key(key))) } else { map(Some(body)) };
        let mut required = BTreeSet::new();
        for section in EDGES {
            for (name, value) in map(map(Some(body)).get(section)) {
                required.extend(to_id(&name, text(Some(&value)))?);
            }
        }
        collector.add(id, released(&meta), required);
    }
    let importers = importers(&root);
    Ok(NodeLock { packages: collector.packages(), directs: Box::new(move |member, name, _| direct(&importers, member, name).and_then(Result::ok).flatten()) })
}

fn importers(root: &Map<String, Value>) -> Map<String, Value> {
    if root.get("importers").is_some_and(Value::is_object) {
        return map(root.get("importers"));
    }
    Map::from_iter([(".".to_owned(), Value::Object(root.clone()))])
}

fn direct(importers: &Map<String, Value>, member: &str, name: &str) -> Option<Result<Option<PackageId>, String>> {
    let importer = map(importers.get(if member.is_empty() { "." } else { member }));
    IMPORTER_SECTIONS.iter().find_map(|section| {
        let entry = map(importer.get(*section)).get(name).cloned()?;
        let resolved = if entry.is_object() { text(entry.get("version")).to_owned() } else { text(Some(&entry)).to_owned() };
        Some(to_id(name, &resolved))
    })
}

fn released(meta: &Map<String, Value>) -> bool {
    let resolution = map(meta.get("resolution"));
    !["tarball", "commit", "repo", "directory", "type"].iter().any(|key| resolution.contains_key(*key))
}

fn to_id(name: &str, value: &str) -> Result<Option<PackageId>, String> {
    if value.is_empty() || value.starts_with("link:") {
        return Ok(None);
    }
    let plain = base_key(value);
    if value.starts_with('/') || plain.find('@').is_some_and(|at| at > 0) {
        return parse_key(&plain).map(Some);
    }
    Ok(Some(npm_id(name, &plain)))
}

/// The key without peer-dependency suffix `(...)` and without the leading `/` of lockfile 6.
fn base_key(key: &str) -> String {
    let plain = key.find('(').map_or(key, |peers| &key[..peers]);
    plain.strip_prefix('/').unwrap_or(plain).to_owned()
}

fn parse_key(key: &str) -> Result<PackageId, String> {
    let plain = base_key(key);
    match plain.rfind('@') {
        Some(at) if at > 0 && at + 1 < plain.len() => Ok(npm_id(&plain[..at], &plain[at + 1..])),
        _ => Err(format!("the package key '{key}' has no version")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V6: &str = "lockfileVersion: '6.0'\n\ndependencies:\n  a:\n    specifier: ^1\n    version: 1.0.0\n  linked:\n    specifier: link:../x\n    version: link:../x\n\ndevDependencies:\n  d:\n    specifier: ^1\n    version: /d@1.0.0\n\npackages:\n\n  /a@1.0.0:\n    resolution: {integrity: sha}\n    dependencies:\n      b: 2.0.0(peer@1.0.0)\n      lnk: link:../x\n    dev: false\n\n  /b@2.0.0:\n    resolution: {tarball: https://x/b.tgz}\n\n  /d@1.0.0:\n    resolution: {integrity: sha}\n";

    #[test]
    fn version_6_reads_packages_importers_and_links() {
        let lock = read(V6).unwrap();
        let a = npm_id("a", "1.0.0");
        assert_eq!(lock.packages[&a].requires, BTreeSet::from([npm_id("b", "2.0.0")]));
        assert!(lock.packages[&a].released && !lock.packages[&npm_id("b", "2.0.0")].released);
        assert_eq!((lock.directs)("", "a", "^1"), Some(a));
        assert_eq!((lock.directs)("", "d", "^1"), Some(npm_id("d", "1.0.0")));
        assert_eq!((lock.directs)("", "linked", "x"), None);
        assert_eq!((lock.directs)("", "nobody", "x"), None);
    }

    #[test]
    fn version_9_keeps_the_graph_in_snapshots_and_the_metadata_in_packages() {
        let text = "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      a:\n        specifier: ^1\n        version: 1.0.0(x@2.0.0)\n  packages/w:\n    dependencies:\n      b:\n        specifier: 1\n        version: 2.0.0\npackages:\n  a@1.0.0:\n    resolution: {integrity: sha}\n  b@2.0.0:\n    resolution: {commit: abc, repo: https://x, type: git}\nsnapshots:\n  a@1.0.0(x@2.0.0):\n    dependencies:\n      b: 2.0.0\n  b@2.0.0: {}\n";
        let lock = read(text).unwrap();
        assert_eq!((lock.directs)("", "a", "^1"), Some(npm_id("a", "1.0.0")));
        assert_eq!((lock.directs)("packages/w", "b", "1"), Some(npm_id("b", "2.0.0")));
        assert_eq!(lock.packages[&npm_id("a", "1.0.0")].requires, BTreeSet::from([npm_id("b", "2.0.0")]));
        assert!(!lock.packages[&npm_id("b", "2.0.0")].released);
    }

    #[test]
    fn a_broken_lockfile_names_the_problem() {
        assert_eq!(read("lockfileVersion: '5.4'\n").err().unwrap(), "unsupported lockfileVersion 5.4");
        assert_eq!(read("lockfileVersion: '6.0'\npackages:\n  /nover:\n    dev: true\n").err().unwrap(), "the package key '/nover' has no version");
        assert_eq!(read("lockfileVersion: '6.0'\npackages:\n  /a@:\n    dev: true\n").err().unwrap(), "the package key '/a@' has no version");
    }
}
