//! `yarn.lock` of Yarn Berry (2 and later): YAML stanzas keyed by descriptors.

use super::lock::{npm_id, Collector, NodeLock};
use super::yaml::{map, parse, text};
use crate::domain::dependency::PackageId;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};

const METADATA: &str = "__metadata";
const WORKSPACE: &str = "@workspace:";
const NPM: &str = "npm:";
const FIRST_SUPPORTED: i64 = 6;

pub fn read(content: &str) -> Result<NodeLock, String> {
    let root = parse(content)?;
    let metadata = text(map(root.get(METADATA)).get("version")).to_owned();
    if !metadata.parse::<i64>().is_ok_and(|version| version >= FIRST_SUPPORTED) {
        return Err(format!("unsupported __metadata version {metadata}"));
    }
    let mut by_descriptor: HashMap<String, Map<String, Value>> = HashMap::new();
    for (header, body) in root.iter().filter(|(header, _)| *header != METADATA) {
        for descriptor in header.split(',') {
            by_descriptor.insert(descriptor.trim().to_owned(), map(Some(body)));
        }
    }
    let mut collector = Collector::default();
    for (header, body) in root.iter().filter(|(header, _)| *header != METADATA && !header.contains(WORKSPACE)) {
        let stanza = map(Some(body));
        let first = header.split(',').next().unwrap_or("").trim();
        collector.add(id(first, &stanza)?, released(&stanza), required(&by_descriptor, &stanza)?);
    }
    let ids = by_descriptor.clone();
    Ok(NodeLock {
        packages: collector.packages(),
        directs: Box::new(move |_, name, range| find(&ids, name, range).and_then(|target| id(name, target).ok())),
    })
}

fn required(by_descriptor: &HashMap<String, Map<String, Value>>, stanza: &Map<String, Value>) -> Result<BTreeSet<PackageId>, String> {
    let mut required = BTreeSet::new();
    for section in ["dependencies", "optionalDependencies"] {
        for (name, range) in map(stanza.get(section)) {
            if let Some(target) = find(by_descriptor, &name, text(Some(&range))) {
                required.insert(id(&name, target)?);
            }
        }
    }
    Ok(required)
}

fn find<'a>(stanzas: &'a HashMap<String, Map<String, Value>>, name: &str, range: &str) -> Option<&'a Map<String, Value>> {
    stanzas.get(&format!("{name}@{range}")).or_else(|| stanzas.get(&format!("{name}@{NPM}{range}")))
}

fn id(descriptor: &str, stanza: &Map<String, Value>) -> Result<PackageId, String> {
    let version = text(stanza.get("version"));
    if version.is_empty() {
        return Err(format!("package {descriptor} has no version"));
    }
    let name = descriptor.get(1..).and_then(|rest| rest.find('@')).map_or(descriptor, |at| &descriptor[..=at]);
    Ok(npm_id(name, version))
}

fn released(stanza: &Map<String, Value>) -> bool {
    let resolution = text(stanza.get("resolution"));
    resolution.contains(&format!("@{NPM}")) || resolution.contains("@patch:")
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = "__metadata:\n  version: 8\n\n\"a@npm:^1.0.0, a@npm:^1.1\":\n  version: 1.1.0\n  resolution: \"a@npm:1.1.0\"\n  dependencies:\n    b: ^2.0.0\n    gone: ^1\n  languageName: node\n\n\"b@npm:^2.0.0\":\n  version: 2.0.0\n  resolution: \"b@git@github.com:o/b.git#c\"\n\n\"root@workspace:.\":\n  version: 0.0.0-use.local\n  resolution: \"root@workspace:.\"\n";

    #[test]
    fn stanzas_requirements_and_release_flags_are_read() {
        let lock = read(LOCK).unwrap();
        let a = npm_id("a", "1.1.0");
        assert_eq!(lock.packages[&a].requires, BTreeSet::from([npm_id("b", "2.0.0")]));
        assert!(lock.packages[&a].released && !lock.packages[&npm_id("b", "2.0.0")].released);
        assert!(!lock.packages.keys().any(|id| id.name == "root"));
        assert_eq!((lock.directs)("", "a", "^1.1"), Some(a.clone()));
        assert_eq!((lock.directs)("", "a", "^1.0.0"), Some(a.clone()));
        assert_eq!((lock.directs)("", "a", "^3"), None);
        assert_eq!((lock.directs)("", "zzz", "1"), None);
    }

    #[test]
    fn scoped_names_and_patched_resolutions_keep_their_scope() {
        let lock = read("__metadata:\n  version: 6\n\"@s/p@patch:@s/p@npm%3A1#x\":\n  version: 1.0.0\n  resolution: \"@s/p@patch:@s/p@npm%3A1.0.0#x\"\n").unwrap();
        assert!(lock.packages[&npm_id("@s/p", "1.0.0")].released);
    }

    #[test]
    fn a_broken_lockfile_names_the_problem() {
        assert_eq!(read("__metadata:\n  version: 5\n").err().unwrap(), "unsupported __metadata version 5");
        assert_eq!(read("a: b\n").err().unwrap(), "unsupported __metadata version ");
        assert_eq!(read("__metadata:\n  version: x\n").err().unwrap(), "unsupported __metadata version x");
        assert_eq!(read("__metadata:\n  version: 6\n\"a@npm:1\":\n  resolution: x\n").err().unwrap(), "package a@npm:1 has no version");
        assert_eq!(read("__metadata:\n  version: 6\nbad line\n").err().unwrap(), "line 3 has a shape the reader does not know");
    }
}
